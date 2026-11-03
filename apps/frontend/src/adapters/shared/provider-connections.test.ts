import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
}));

vi.mock("#platform", () => ({
  invoke: mocks.invoke,
}));

import {
  completePlaidConnection,
  completePlaidUpdate,
  listProviderConnections,
  listReissuedPlaidAccounts,
  moveReissuedPlaidAccount,
  startPlaidUpdate,
  startProviderConnection,
} from "./provider-connections";

describe("provider-connections shared adapter", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("returns typed provider connection statuses without secret fields", async () => {
    const response = [
      { provider: "investec", status: "configured", message: "Configured." },
      { provider: "mercury", status: "configured", message: "Configured." },
      { provider: "plaid", status: "configured", message: "Ready." },
      { provider: "snaptrade", status: "configured", message: "Ready." },
    ];
    mocks.invoke.mockResolvedValue(response);

    const result = await listProviderConnections();

    expect(result).toEqual(response);
    expect(mocks.invoke).toHaveBeenCalledWith("list_provider_connections");
    for (const provider of result) {
      expect(Object.keys(provider)).not.toContain("accessToken");
      expect(Object.keys(provider)).not.toContain("secret");
    }
  });

  it("returns only the short-lived provider start material", async () => {
    const response = {
      provider: "plaid",
      status: "link_ready",
      message: "Ready.",
      linkToken: "link-short-lived",
      continuationToken: "continuation-short-lived",
    };
    mocks.invoke.mockResolvedValue(response);

    await expect(startProviderConnection("plaid")).resolves.toEqual(response);
    expect(mocks.invoke).toHaveBeenCalledWith("start_provider_connection", { provider: "plaid" });
  });

  it("starts an existing Plaid Item update without exposing a durable token", async () => {
    const response = {
      provider: "plaid",
      status: "link_ready",
      message: "Ready to add accounts.",
      linkToken: "link-short-lived",
      continuationToken: "continuation-short-lived",
    };
    mocks.invoke.mockResolvedValue(response);

    await expect(startPlaidUpdate()).resolves.toEqual(response);
    expect(mocks.invoke).toHaveBeenCalledWith("start_plaid_update");
  });

  it("targets one exact Plaid Item when a connection is selected", async () => {
    const response = {
      provider: "plaid",
      status: "link_ready",
      message: "Ready to add accounts.",
      linkToken: "link-short-lived",
      continuationToken: "continuation-short-lived",
    };
    mocks.invoke.mockResolvedValue(response);

    await expect(startPlaidUpdate("item-2")).resolves.toEqual(response);
    expect(mocks.invoke).toHaveBeenCalledWith("start_plaid_update", { connectionId: "item-2" });
  });

  it("sends Plaid completion tokens only to the completion command", async () => {
    const response = { provider: "plaid", status: "completed", message: "Connected." };
    mocks.invoke.mockResolvedValue(response);

    await expect(
      completePlaidConnection("public-short-lived", "continuation-short-lived"),
    ).resolves.toEqual(response);
    expect(mocks.invoke).toHaveBeenCalledWith("complete_plaid_connection", {
      publicToken: "public-short-lived",
      continuationToken: "continuation-short-lived",
    });
  });

  it("completes an existing Plaid Item update with only its continuation", async () => {
    const response = { provider: "plaid", status: "pending", message: "Choose accounts." };
    mocks.invoke.mockResolvedValue(response);

    await expect(completePlaidUpdate("continuation-short-lived")).resolves.toEqual(response);
    expect(mocks.invoke).toHaveBeenCalledWith("complete_plaid_update", {
      continuationToken: "continuation-short-lived",
    });
  });

  it("lists and moves re-issued Plaid accounts by their exact entry", async () => {
    const entry = { accountId: "acct-1", connectionId: "item-2", providerAccountId: "plaid-9" };
    mocks.invoke.mockResolvedValueOnce([entry]);
    await expect(listReissuedPlaidAccounts()).resolves.toEqual([entry]);
    expect(mocks.invoke).toHaveBeenCalledWith("list_reissued_plaid_accounts");

    mocks.invoke.mockResolvedValueOnce({ accountId: "acct-1" });
    await expect(moveReissuedPlaidAccount(entry)).resolves.toEqual({ accountId: "acct-1" });
    expect(mocks.invoke).toHaveBeenCalledWith("move_reissued_plaid_account", entry);
  });

  it("propagates backend failures", async () => {
    mocks.invoke.mockRejectedValue(new Error("Provider connection service is unavailable."));

    await expect(listProviderConnections()).rejects.toThrow("unavailable");
    await expect(startProviderConnection("snaptrade")).rejects.toThrow("unavailable");
    await expect(startPlaidUpdate()).rejects.toThrow("unavailable");
    await expect(completePlaidConnection("public-token", "continuation-token")).rejects.toThrow(
      "unavailable",
    );
    await expect(completePlaidUpdate("continuation-token")).rejects.toThrow("unavailable");
  });
});
