import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { listProviderConnections, type ProviderConnectionStatus } from "@/adapters";
import { accountBankName, useAccountBankName } from "./use-account-bank-name";

vi.mock("@/adapters", () => ({ listProviderConnections: vi.fn() }));

const connections: ProviderConnectionStatus[] = [
  { provider: "investec", status: "configured", message: "Provider is configured." },
  {
    provider: "plaid",
    status: "configured",
    message: "Provider is configured.",
    connections: [
      {
        connectionId: "item-1",
        label: "Checking •••• 1234",
        institutionName: "Example Bank",
        providerAccountIds: ["account-1", "account-2"],
        needsReauth: false,
      },
      {
        connectionId: "item-2",
        label: "Savings",
        providerAccountIds: ["account-3"],
        needsReauth: false,
      },
    ],
  },
];

function wrapper({ children }: { children: ReactNode }) {
  return <QueryClientProvider client={new QueryClient()}>{children}</QueryClientProvider>;
}

describe("accountBankName", () => {
  it("names a direct bank provider without any connection data", () => {
    expect(accountBankName({ provider: "investec", providerAccountId: "a" })).toBe("Investec");
    expect(accountBankName({ provider: "MERCURY" })).toBe("Mercury");
  });

  it("names a Plaid account after the bank of its connection", () => {
    const plaid = (providerAccountId: string) =>
      accountBankName({ provider: "plaid", providerAccountId }, connections);
    expect(plaid("account-2")).toBe("Example Bank");
    // Plaid has not reported a bank for this connection yet.
    expect(plaid("account-3")).toBeUndefined();
    expect(plaid("account-unknown")).toBeUndefined();
  });

  it("is undefined for manual accounts and providers whose bank is not known", () => {
    expect(accountBankName({}, connections)).toBeUndefined();
    expect(accountBankName({ provider: "plaid" }, connections)).toBeUndefined();
    expect(
      accountBankName({ provider: "snaptrade", providerAccountId: "account-1" }, connections),
    ).toBeUndefined();
  });
});

describe("useAccountBankName", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("resolves Plaid accounts once the connections have loaded", async () => {
    vi.mocked(listProviderConnections).mockResolvedValue(connections);
    const { result } = renderHook(() => useAccountBankName(), { wrapper });
    const account = { provider: "plaid", providerAccountId: "account-1" };

    expect(result.current(account)).toBeUndefined();
    expect(result.current({ provider: "mercury" })).toBe("Mercury");
    await waitFor(() => expect(result.current(account)).toBe("Example Bank"));
  });

  it("keeps direct banks and leaves Plaid accounts unknown when the connections cannot be loaded", async () => {
    vi.mocked(listProviderConnections).mockRejectedValue(new Error("unavailable"));
    const { result } = renderHook(() => useAccountBankName(), { wrapper });

    await waitFor(() => expect(listProviderConnections).toHaveBeenCalled());
    expect(result.current({ provider: "plaid", providerAccountId: "account-1" })).toBeUndefined();
    expect(result.current({ provider: "investec" })).toBe("Investec");
  });
});
