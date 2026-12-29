import { useState } from "react";

import { labels } from "#src/labels";

import { Controls } from "./controls";
import { EntityList } from "./entity-list";
import { EntitySheet } from "./entity-sheet";
import { Facts } from "./facts";
import { Reasons } from "./reasons-panel";
import { useWorld } from "./use-world";
import { ValueChart } from "./value-chart";

/** The window on the world: its time, the list, one entity, and why a value is what it is. */
export function Inspector() {
  const { status, day, entities, view, pace, stopped, watch, retry, setPace, step } = useWorld();
  const [property, setProperty] = useState<string | null>(null);
  const value = view?.values.find((each) => each.property === property);

  return (
    <div className="window">
      <header>
        <b>{labels.title}</b>
        {day !== null && <span>{labels.world(day)}</span>}
        <Controls pace={pace} disabled={status !== "connected"} onPace={setPace} onStep={step} />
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
      {stopped && (
        <div className="alert" role="alert">
          {labels.dayFailed}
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
            {view && value && day !== null && (
              <ValueChart value={value} entity={view.id} facts={view.facts} today={day} />
            )}
            {view && <Facts facts={view.facts} />}
          </main>
          <aside>
            <h2>{labels.why}</h2>
            {view && value && day !== null ? (
              <Reasons view={view} value={value} today={day} />
            ) : (
              <p className="muted">{labels.pickValue}</p>
            )}
          </aside>
        </div>
      )}
    </div>
  );
}
