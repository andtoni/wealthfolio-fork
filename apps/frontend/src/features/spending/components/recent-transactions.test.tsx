import { render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it, vi } from "vitest";

import type { CashActivity } from "../types/cash-activity";
import { RecentTransactions } from "./recent-transactions";

const taxonomies = vi.hoisted(() => ({ loaded: true }));

vi.mock("@/hooks/use-taxonomies", () => ({
  useTaxonomy: (id: string) => ({
    data: taxonomies.loaded
      ? {
          categories:
            id === "income_sources"
              ? [{ id: "salary", taxonomyId: id, name: "Salary", parentId: null }]
              : [],
        }
      : undefined,
  }),
}));

const deposit = {
  id: "dep-1",
  accountId: "acct-1",
  activityType: "DEPOSIT",
  activityDate: "2026-10-11T08:00:00Z",
  amount: "1000",
  currency: "ZAR",
  notes: "Employer",
  cashFlowBucket: "income",
  assignments: [
    { id: "a1", activityId: "dep-1", taxonomyId: "income_sources", categoryId: "salary" },
  ],
  splits: [],
} as unknown as CashActivity;

describe("RecentTransactions", () => {
  it("shows the category of an income transaction", () => {
    render(
      <MemoryRouter>
        <RecentTransactions activities={[deposit]} />
      </MemoryRouter>,
    );

    expect(screen.getByText("Salary")).toBeInTheDocument();
  });

  it("does not call a transaction uncategorized while categories load", () => {
    taxonomies.loaded = false;

    render(
      <MemoryRouter>
        <RecentTransactions activities={[deposit]} />
      </MemoryRouter>,
    );

    expect(screen.queryByText(/uncategorized/i)).not.toBeInTheDocument();
  });
});
