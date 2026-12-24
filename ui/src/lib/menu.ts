export interface MenuItem {
  label: string;
  /** Why it cannot be used right now. */
  reason?: string;
  run(): void;
}
