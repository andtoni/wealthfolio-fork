//! Categories guessed by the assistant's model for the uncategorized
//! transactions that have no suggestion from their merchant's history.

use log::warn;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use wealthfolio_agent_tools::tools::categorization_context::build_category_path;
use wealthfolio_spending::cash_activities::CashActivity;
use wealthfolio_spending::categorization_rules::{
    CategorizationRulesService, CategorySuggestion, LabelledName,
};

use crate::env::AiEnvironment;
use crate::error::AiError;
use crate::one_shot::prompt_once;
use crate::providers::ProviderService;

/// Transactions sent to the model in one request.
const MAX_PER_REQUEST: usize = 120;
/// Room for one short pair per transaction.
const MAX_ANSWER_TOKENS: u64 = 4_000;

/// A category the model may choose, under the short code it is shown as.
struct Choice {
    code: String,
    taxonomy_id: String,
    taxonomy_name: String,
    category_id: String,
    path: String,
}

pub struct CategoryGuesser<E: AiEnvironment> {
    env: Arc<E>,
    rules: Arc<CategorizationRulesService>,
    /// The category guessed for each activity already asked about; `None`
    /// where the model had no answer. Held while asking, so a transaction is
    /// only ever sent once.
    guessed: Mutex<HashMap<String, Option<String>>>,
}

impl<E: AiEnvironment> CategoryGuesser<E> {
    pub fn new(env: Arc<E>, rules: Arc<CategorizationRulesService>) -> Self {
        Self {
            env,
            rules,
            guessed: Mutex::new(HashMap::new()),
        }
    }

    /// A guessed category for each uncategorized activity that has no
    /// suggestion from history. Empty when no assistant provider is set up.
    pub async fn guesses(
        &self,
        account_ids: &[String],
    ) -> Result<Vec<CategorySuggestion>, AiError> {
        let Some((provider_id, model_id)) =
            ProviderService::new(self.env.clone()).background_model()
        else {
            return Ok(Vec::new());
        };
        let inputs = self
            .rules
            .guess_inputs(account_ids)
            .await
            .map_err(|e| AiError::Internal(e.to_string()))?;
        let choices = self.choices()?;

        let mut guessed = self.guessed.lock().await;
        let pending: Vec<&(CashActivity, &'static str)> = inputs
            .unsuggested
            .iter()
            .filter(|(row, _)| !guessed.contains_key(&row.activity.id))
            .take(MAX_PER_REQUEST)
            .collect();
        if !pending.is_empty() {
            let prompt = build_prompt(&choices, &inputs.examples, &pending);
            let answer = prompt_once(
                &self.env,
                &provider_id,
                &model_id,
                &prompt,
                MAX_ANSWER_TOKENS,
            )
            .await
            .inspect_err(|e| warn!("Category guess failed with model '{model_id}': {e}"))?;
            let picked = parse_answer(&answer, &choices, &pending);
            for (row, _) in &pending {
                guessed.insert(
                    row.activity.id.clone(),
                    picked.get(row.activity.id.as_str()).cloned(),
                );
            }
        }

        Ok(inputs
            .unsuggested
            .into_iter()
            .filter_map(|(row, taxonomy_id)| {
                let category_id = guessed.get(&row.activity.id)?.clone()?;
                // The category may have been deleted since it was guessed.
                choices
                    .iter()
                    .any(|c| c.taxonomy_id == taxonomy_id && c.category_id == category_id)
                    .then(|| CategorySuggestion {
                        activity_id: row.activity.id.clone(),
                        activity: row,
                        taxonomy_id: taxonomy_id.to_string(),
                        category_id,
                        agreeing: 0,
                        total: 0,
                    })
            })
            .collect())
    }

    /// Every activity category, coded `c1`, `c2`, … in a stable order.
    fn choices(&self) -> Result<Vec<Choice>, AiError> {
        let taxonomies = self
            .env
            .taxonomy_service()
            .get_taxonomies_with_categories()
            .map_err(|e| AiError::Internal(e.to_string()))?;
        let mut choices = Vec::new();
        for entry in taxonomies.iter().filter(|t| t.taxonomy.scope == "activity") {
            let by_id: HashMap<&str, &_> = entry
                .categories
                .iter()
                .map(|c| (c.id.as_str(), c))
                .collect();
            for category in &entry.categories {
                choices.push(Choice {
                    code: format!("c{}", choices.len() + 1),
                    taxonomy_id: entry.taxonomy.id.clone(),
                    taxonomy_name: entry.taxonomy.name.clone(),
                    category_id: category.id.clone(),
                    path: build_category_path(category, &by_id),
                });
            }
        }
        Ok(choices)
    }
}

fn build_prompt(
    choices: &[Choice],
    examples: &[LabelledName],
    pending: &[&(CashActivity, &'static str)],
) -> String {
    let code_of = |taxonomy_id: &str, category_id: &str| {
        choices
            .iter()
            .find(|c| c.taxonomy_id == taxonomy_id && c.category_id == category_id)
            .map(|c| c.code.as_str())
    };
    let kind_of = |taxonomy_id: &'static str| {
        choices
            .iter()
            .find(|c| c.taxonomy_id == taxonomy_id)
            .map_or(taxonomy_id, |c| c.taxonomy_name.as_str())
    };

    let mut prompt = String::from(
        "You categorize bank transactions for a personal budget.\n\
Give each transaction the one category that fits it best, chosen only from the \
categories listed for its kind. The examples show how this person labelled earlier \
transactions; follow them where a name is similar. Answer null only when no \
category could reasonably fit.\n",
    );
    let mut kind = "";
    for choice in choices {
        if choice.taxonomy_name != kind {
            kind = &choice.taxonomy_name;
            prompt.push_str(&format!("\nCategories for kind \"{kind}\":\n"));
        }
        prompt.push_str(&format!("{} {}\n", choice.code, choice.path));
    }
    prompt.push_str("\nExamples (name => category):\n");
    for example in examples {
        if let Some(code) = code_of(&example.taxonomy_id, &example.category_id) {
            prompt.push_str(&format!("{} => {code}\n", one_line(&example.name)));
        }
    }
    prompt.push_str("\nTransactions (number | kind | amount | name):\n");
    for (number, (row, taxonomy_id)) in pending.iter().enumerate() {
        let activity = &row.activity;
        let amount = activity
            .amount
            .map(|a| format!("{} {}", a.abs().round_dp(2), activity.currency))
            .unwrap_or_default();
        prompt.push_str(&format!(
            "{} | {} | {} | {}\n",
            number + 1,
            kind_of(taxonomy_id),
            amount,
            one_line(activity.notes.as_deref().unwrap_or("")),
        ));
    }
    prompt.push_str(
        "\nAnswer with only a JSON array of [number, category] pairs, one per transaction, \
for example [[1,\"c4\"],[2,null]].",
    );
    prompt
}

/// The category id chosen for each pending activity id. Anything the model
/// returns that is not a listed category of the transaction's own kind is dropped.
fn parse_answer<'a>(
    answer: &str,
    choices: &[Choice],
    pending: &[&'a (CashActivity, &'static str)],
) -> HashMap<&'a str, String> {
    let json = match (answer.find('['), answer.rfind(']')) {
        (Some(start), Some(end)) if start < end => &answer[start..=end],
        _ => return HashMap::new(),
    };
    let pairs: Vec<(usize, Option<String>)> = serde_json::from_str(json).unwrap_or_default();
    pairs
        .into_iter()
        .filter_map(|(number, code)| {
            let (row, taxonomy_id) = pending.get(number.checked_sub(1)?)?;
            let code = code?;
            let choice = choices
                .iter()
                .find(|c| c.code == code && c.taxonomy_id == *taxonomy_id)?;
            Some((row.activity.id.as_str(), choice.category_id.clone()))
        })
        .collect()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(code: &str, taxonomy_id: &str, category_id: &str, path: &str) -> Choice {
        Choice {
            code: code.to_string(),
            taxonomy_id: taxonomy_id.to_string(),
            taxonomy_name: taxonomy_id.to_string(),
            category_id: category_id.to_string(),
            path: path.to_string(),
        }
    }

    fn row(id: &str, name: &str) -> (CashActivity, &'static str) {
        let row = serde_json::from_value(serde_json::json!({
            "id": id,
            "accountId": "acct1",
            "activityType": "WITHDRAWAL",
            "status": "POSTED",
            "activityDate": "2026-10-12T00:00:00Z",
            "amount": "45.5",
            "currency": "ZAR",
            "notes": name,
            "isUserModified": false,
            "needsReview": false,
            "createdAt": "2026-10-12T00:00:00Z",
            "updatedAt": "2026-10-12T00:00:00Z",
            "cashFlowBucket": "spending",
            "assignments": [],
        }))
        .unwrap();
        (row, "spending")
    }

    #[test]
    fn prompt_lists_categories_examples_and_numbered_transactions() {
        let choices = [
            choice("c1", "spending", "groceries", "Food / Groceries"),
            choice("c2", "income", "salary", "Salary"),
        ];
        let examples = [
            LabelledName {
                name: "Samplemart\n Plaza".to_string(),
                taxonomy_id: "spending".to_string(),
                category_id: "groceries".to_string(),
            },
            LabelledName {
                name: "Old shop".to_string(),
                taxonomy_id: "spending".to_string(),
                category_id: "deleted".to_string(),
            },
        ];
        let rows = [row("a1", "Yoco *Sample Bakery")];
        let pending: Vec<&(CashActivity, &'static str)> = rows.iter().collect();

        let prompt = build_prompt(&choices, &examples, &pending);

        assert!(prompt.contains("Categories for kind \"spending\":\nc1 Food / Groceries\n"));
        assert!(prompt.contains("Categories for kind \"income\":\nc2 Salary\n"));
        assert!(prompt.contains("Samplemart Plaza => c1\n"));
        assert!(!prompt.contains("Old shop"));
        assert!(prompt.contains("1 | spending | 45.5 ZAR | Yoco *Sample Bakery\n"));
    }

    #[test]
    fn answer_keeps_only_listed_categories_of_the_transactions_own_kind() {
        let choices = [
            choice("c1", "spending", "groceries", "Groceries"),
            choice("c2", "income", "salary", "Salary"),
        ];
        let rows = [row("a1", "Bakery"), row("a2", "Unknown"), row("a3", "Shop")];
        let pending: Vec<&(CashActivity, &'static str)> = rows.iter().collect();

        let picked = parse_answer(
            "Here you go:\n[[1,\"c1\"],[2,null],[3,\"c2\"],[9,\"c1\"],[0,\"c1\"]]",
            &choices,
            &pending,
        );

        assert_eq!(picked.len(), 1, "{picked:?}");
        assert_eq!(picked["a1"], "groceries");
        assert!(parse_answer("no idea", &choices, &pending).is_empty());
    }
}
