/** The package managers next to winget, in the order of their page. The names are their own and stay the same everywhere. */
export const ROWS = [
  { key: 'winget', name: 'winget', group: 'forApps' },
  { key: 'store', name: 'Microsoft Store', group: 'forApps' },
  { key: 'scoop', name: 'Scoop', group: 'forApps' },
  { key: 'choco', name: 'Chocolatey', group: 'forApps' },
  { key: 'npm', name: 'npm', group: 'forCode' },
  { key: 'pnpm', name: 'pnpm', group: 'forCode' },
  { key: 'bun', name: 'Bun', group: 'forCode' },
  { key: 'pip', name: 'pip', group: 'forCode' },
  { key: 'uv', name: 'uv', group: 'forCode' },
  { key: 'dotnet', name: '.NET Tool', group: 'forCode' },
  { key: 'cargo', name: 'Cargo', group: 'forCode' },
  { key: 'powershell', name: 'PowerShell Gallery', group: 'forCode' },
  { key: 'vcpkg', name: 'vcpkg', group: 'forCode' },
  { key: 'brew', name: 'Homebrew', group: 'inLinux' },
  { key: 'snap', name: 'Snap', group: 'inLinux' },
  { key: 'apt', name: 'APT', group: 'inLinux' },
] as const;
export const GROUPS = ['forApps', 'forCode', 'inLinux'] as const;

const NAMES: ReadonlyMap<string, string> = new Map(ROWS.map(({ key, name }) => [key, name]));
/** As in the ids, where the two kinds of PowerShell are apart. */
const PARTS_NAMES: Record<string, string> = { ps5: 'Windows PowerShell', ps7: 'PowerShell 7' };
export const nameOf = (key: string): string => NAMES.get(key) ?? PARTS_NAMES[key] ?? key;

/** Two of them stand in one row, and one is no row at all. */
const ROW_OF: Record<string, string> = { ps5: 'powershell', ps7: 'powershell', wsl: 'wsl' };
/** How ids of packages begin, as in `packages/src/managers/mod.rs`. */
const PARTS = new Set([...ROWS.map((r) => r.key as string).filter((key) => key !== 'winget' && key !== 'powershell'), ...Object.keys(ROW_OF)]);

/** The row that the package with this id belongs to. Null for winget, and for what Janitor gets straight from its maker. */
export function managerOf(id: string): string | null {
  const part = id.slice(0, Math.max(0, id.indexOf(':')));
  return PARTS.has(part) ? (ROW_OF[part] ?? part) : null;
}
