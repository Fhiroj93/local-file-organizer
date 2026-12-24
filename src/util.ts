export function size(b: number): string {
  let u = 0;
  while (b >= 1024 && u < 4) { b /= 1024; u++; }
  return `${u && b < 100 ? b.toFixed(1) : Math.round(b)} ${["B", "KB", "MB", "GB", "TB"][u]}`;
}
export const count = (n: number, one: string, many = one + "s") => `${n.toLocaleString()} ${n === 1 ? one : many}`;
export const sep = (path: string) => (path.includes("\\") ? "\\" : "/");
export const base = (path: string) => path.split(/[\\/]/).pop() ?? path;
export const parent = (path: string, root: string) => path.slice(root.length + 1, -base(path).length - 1);
export const day = (iso: string) => new Date(iso).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
