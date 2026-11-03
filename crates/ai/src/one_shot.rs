//! One prompt in, one text answer out, with whichever provider is asked for.

use reqwest::Client as HttpClient;
use rig::{
    client::{CompletionClient, Nothing},
    completion::Prompt,
    providers::{anthropic, gemini, groq, ollama, openai, openrouter},
};
use std::sync::Arc;

use crate::env::AiEnvironment;
use crate::error::AiError;
use crate::provider_urls::ensure_openai_v1_base_url;
use crate::providers::ProviderService;

/// Send `prompt` to `model_id` and return its text. `max_tokens` bounds the
/// answer where the provider requires a bound.
pub(crate) async fn prompt_once<E: AiEnvironment>(
    env: &Arc<E>,
    provider_id: &str,
    model_id: &str,
    prompt: &str,
    max_tokens: u64,
) -> Result<String, AiError> {
    let provider_service = ProviderService::new(env.clone());
    let api_key = provider_service.get_api_key(provider_id)?;
    let provider_url = provider_service.get_provider_url(provider_id);

    Ok(match provider_id {
        "anthropic" => {
            let key = api_key.ok_or_else(|| AiError::MissingApiKey(provider_id.to_string()))?;
            let mut builder = anthropic::Client::<HttpClient>::builder().api_key(&key);
            if let Some(url) = provider_url {
                builder = builder.base_url(&url);
            }
            let client = builder
                .build()
                .map_err(|e| AiError::Provider(e.to_string()))?;
            client
                .agent(model_id)
                .max_tokens(max_tokens)
                .build()
                .prompt(prompt)
                .await
                .map_err(|e| AiError::Provider(e.to_string()))?
        }
        "gemini" | "google" => {
            let key = api_key.ok_or_else(|| AiError::MissingApiKey(provider_id.to_string()))?;
            let mut builder = gemini::Client::<HttpClient>::builder().api_key(&key);
            if let Some(url) = provider_url {
                builder = builder.base_url(&url);
            }
            let client = builder
                .build()
                .map_err(|e| AiError::Provider(e.to_string()))?;
            client
                .agent(model_id)
                .build()
                .prompt(prompt)
                .await
                .map_err(|e| AiError::Provider(e.to_string()))?
        }
        "groq" => {
            let key = api_key.ok_or_else(|| AiError::MissingApiKey(provider_id.to_string()))?;
            let mut builder = groq::Client::<HttpClient>::builder().api_key(&key);
            if let Some(url) = provider_url {
                let normalized = ensure_openai_v1_base_url(&url);
                builder = builder.base_url(&normalized);
            }
            let client = builder
                .build()
                .map_err(|e| AiError::Provider(e.to_string()))?;
            client
                .agent(model_id)
                .build()
                .prompt(prompt)
                .await
                .map_err(|e| AiError::Provider(e.to_string()))?
        }
        "ollama" => {
            let mut builder = ollama::Client::<HttpClient>::builder().api_key(Nothing);
            if let Some(url) = provider_url {
                builder = builder.base_url(&url);
            }
            let client = builder
                .build()
                .map_err(|e| AiError::Provider(e.to_string()))?;
            client
                .agent(model_id)
                .build()
                .prompt(prompt)
                .await
                .map_err(|e| AiError::Provider(e.to_string()))?
        }
        "openrouter" => {
            let key = api_key.ok_or_else(|| AiError::MissingApiKey(provider_id.to_string()))?;
            let mut builder = openrouter::Client::<HttpClient>::builder().api_key(&key);
            if let Some(url) = provider_url {
                let normalized = ensure_openai_v1_base_url(&url);
                builder = builder.base_url(&normalized);
            }
            let client = builder
                .build()
                .map_err(|e| AiError::Provider(e.to_string()))?;
            client
                .agent(model_id)
                .build()
                .prompt(prompt)
                .await
                .map_err(|e| AiError::Provider(e.to_string()))?
        }
        _ => {
            // Default to OpenAI-compatible
            let key = api_key.ok_or_else(|| AiError::MissingApiKey(provider_id.to_string()))?;
            let mut builder = openai::CompletionsClient::<HttpClient>::builder().api_key(&key);
            if let Some(url) = provider_url {
                let normalized = ensure_openai_v1_base_url(&url);
                builder = builder.base_url(&normalized);
            }
            let client = builder
                .build()
                .map_err(|e| AiError::Provider(e.to_string()))?;
            client
                .agent(model_id)
                .build()
                .prompt(prompt)
                .await
                .map_err(|e| AiError::Provider(e.to_string()))?
        }
    })
}
