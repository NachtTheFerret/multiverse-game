import type { SplitView } from "#src/generated/protocol";
import { labels } from "#src/labels";
import { shown } from "#src/shown";

/** Why a group splits over a bar at the next check, or why it does not. */
export function splitSays(split: SplitView): string {
  const bound = shown(split.bound);
  const { below, above, needed } = split;
  if (!split.splits) {
    return labels.splitNever;
  }
  if (below >= needed && above >= needed) {
    return split.full ? labels.splitFull : labels.splitDue(below, above, bound);
  }
  if (below === 0) {
    return labels.splitNobodyBelow(bound);
  }
  if (above === 0) {
    return labels.splitNobodyAbove(bound);
  }
  return labels.splitTooFew(below, above, bound, needed);
}
