import type { Pace } from "#src/generated/protocol";
import { labels } from "#src/labels";

type Props = {
  pace: Pace;
  disabled: boolean;
  onPace: (pace: Pace) => void;
  onStep: () => void;
};

const FAST_PACES = ["fast", "faster", "game"] as const;

/** How fast the world goes: paused, one day, or one of the paces. */
export function Controls({ pace, disabled, onPace, onStep }: Props) {
  const button = (each: Pace) => (
    <button
      type="button"
      key={each}
      disabled={disabled}
      aria-pressed={pace === each}
      onClick={() => onPace(each)}
    >
      {labels.paces[each]}
    </button>
  );
  return (
    <div className="controls" role="group" aria-label={labels.time}>
      {button("paused")}
      <button type="button" disabled={disabled} onClick={onStep}>
        {labels.step}
      </button>
      {FAST_PACES.map(button)}
    </div>
  );
}
