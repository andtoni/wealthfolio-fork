import { listProviderConnections, type ProviderConnectionStatus } from "@/adapters";
import type { Account } from "@/lib/types";
import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";

type BankAccount = Pick<Account, "provider" | "providerAccountId">;

// Providers that are themselves the bank.
const DIRECT_BANKS: Record<string, string> = {
  investec: "Investec",
  mercury: "Mercury",
};

/** The bank an account is held at, or undefined when it is not known. */
export function accountBankName(
  account: BankAccount,
  connections: ProviderConnectionStatus[] = [],
): string | undefined {
  const provider = account.provider?.toLowerCase();
  if (!provider) return undefined;
  if (Object.hasOwn(DIRECT_BANKS, provider)) return DIRECT_BANKS[provider];
  if (provider !== "plaid" || !account.providerAccountId) return undefined;
  const providerAccountId = account.providerAccountId;
  return connections
    .find((status) => status.provider === "plaid")
    ?.connections?.find((connection) => connection.providerAccountIds.includes(providerAccountId))
    ?.institutionName;
}

/**
 * Returns a lookup from an account to its bank name. Plaid accounts resolve
 * once the provider connections have loaded and stay undefined if they cannot
 * be loaded.
 */
export function useAccountBankName(): (account: BankAccount) => string | undefined {
  const { data } = useQuery({
    queryKey: ["provider-connections"],
    queryFn: listProviderConnections,
    staleTime: 5 * 60_000,
    retry: false,
  });
  return useCallback((account) => accountBankName(account, data), [data]);
}
