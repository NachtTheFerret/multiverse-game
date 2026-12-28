import type { EntityView, ValueView } from "#src/generated/protocol";
import { labels } from "#src/labels";

import { isLimited, reasonBoxes } from "./reasons";

/** Where a value comes from: the sources in order, the one that answered marked. */
export function Reasons({ view, value }: { view: EntityView; value: ValueView }) {
  return (
    <>
      <div>{labels.valueOf(value.name, view.name)}</div>
      <div className="big">{value.value}</div>
      <p className="muted">{labels.firstAnswer}</p>
      <ol>
        {reasonBoxes(value, view.name, view.birth_profile).map((box, index) => (
          <li key={box.title} className={box.state}>
            <b>
              {index + 1}. {box.title} {box.state === "answered" && "✓"}
            </b>
            {box.lines.map((line) => (
              <div key={line}>{line}</div>
            ))}
          </li>
        ))}
      </ol>
      {isLimited(value) && <p>{labels.limited(value.min, value.max)}</p>}
    </>
  );
}
