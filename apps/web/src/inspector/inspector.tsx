import { useState } from "react";

import { labels } from "#src/labels";

import { EntityList } from "./entity-list";
import { EntitySheet } from "./entity-sheet";
import { Reasons } from "./reasons-panel";
import { useWorld } from "./use-world";

/** The read-only window on the world: the list, one entity, and why a value is what it is. */
export function Inspector() {
  const { status, day, entities, view, watch, retry } = useWorld();
  const [property, setProperty] = useState<string | null>(null);
  const value = view?.values.find((each) => each.property === property);

  return (
    <div className="window">
      <header>
        <b>{labels.title}</b>
        {day !== null && <span>{labels.world(day)}</span>}
        <span className="state">
          <span className={status === "connected" ? "dot on" : "dot"}>●</span>{" "}
          {status === "connected" ? labels.connected : labels.disconnected}
        </span>
      </header>
      {(status === "unreachable" || status === "outdated") && (
        <div className="alert" role="alert">
          {status === "outdated" ? labels.outdated : labels.unreachable(day)}
          <button type="button" onClick={retry}>
            {labels.retry}
          </button>
        </div>
      )}
      {status === "loading" && entities.length === 0 && <p className="loading">{labels.loading}</p>}
      {entities.length > 0 && (
        <div className="columns">
          <EntityList entities={entities} selected={view?.id} onSelect={watch} />
          <main>
            {view && (
              <EntitySheet view={view} property={property} onEntity={watch} onValue={setProperty} />
            )}
          </main>
          <aside>
            <h2>{labels.why}</h2>
            {view && value ? (
              <Reasons view={view} value={value} />
            ) : (
              <p className="muted">{labels.pickValue}</p>
            )}
          </aside>
        </div>
      )}
    </div>
  );
}
