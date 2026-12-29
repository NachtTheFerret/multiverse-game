import type { FactView } from "#src/generated/protocol";
import { labels } from "#src/labels";

import { factText } from "./movement";

/** What happened lately, the newest first. */
export function Facts({ facts }: { facts: FactView[] }) {
  return (
    <section>
      <h2>{labels.journal}</h2>
      {facts.length === 0 && <p className="muted">{labels.quiet}</p>}
      <table className="facts">
        <tbody>
          {facts.map((fact) => (
            <tr key={`${fact.day} ${fact.act} ${fact.actor.id}`}>
              <td>{labels.day(fact.day)}</td>
              <td>
                <b>{fact.act}</b> · {factText(fact)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
