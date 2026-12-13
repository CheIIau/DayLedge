/** Converts an unknown invoke rejection into a user-facing message. */
export function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}
