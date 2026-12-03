export function tileClass(highlighted: boolean): string {
  return `rounded-[10px] border px-3 py-2 ${highlighted ? "border-frame bg-base-300" : "border-line bg-base-100"}`;
}
