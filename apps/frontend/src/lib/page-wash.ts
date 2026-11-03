/** How strongly the wash tints the page; a chart that sits on it ends its own fill here. */
export const PAGE_WASH_OPACITY = 0.1;

/**
 * The colour wash of the Investments and Net Worth tabs: it fades into the page background
 * and stays there, however long the page is. It starts at the foot of the chart, which is
 * `chartHeight` pixels tall and ends its own fill at the same strength, so the page above
 * the chart's line stays plain and the colour below it runs on without a seam.
 */
export function pageWash(color: string, chartHeight: number): string {
  const tint = `color-mix(in srgb, ${color} ${PAGE_WASH_OPACITY * 100}%, transparent)`;
  return `linear-gradient(to bottom, transparent ${chartHeight}px, ${tint} ${chartHeight}px, transparent ${chartHeight + 480}px)`;
}
