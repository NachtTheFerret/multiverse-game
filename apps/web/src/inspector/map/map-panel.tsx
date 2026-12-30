import type { Link, TripView } from "#src/generated/protocol";
import { labels } from "#src/labels";

/** The ships that stand still on one body. */
export type Quay = { id: string; name: string; ships: Link[] };

type Props = {
  trips: TripView[];
  quays: Quay[];
  chosen: string | null;
  openQuay: string | null;
  onChoose: (id: string) => void;
  onQuay: (id: string) => void;
  onEntity: (id: string) => void;
};

/** The list beside the map: who is on the way, who is at a quay, and what the drawing says. */
export function MapPanel({ trips, quays, chosen, openQuay, onChoose, onQuay, onEntity }: Props) {
  return (
    <aside>
      {trips.length === 0 && <p className="muted">{labels.nobodyUnderWay}</p>}
      {trips.length > 0 && <h2>{labels.enRoute}</h2>}
      {trips.map((trip, rank) => (
        <section key={trip.traveller.id} className={`card trip tone-${rank % 6}`}>
          <button
            type="button"
            className="pick"
            aria-pressed={chosen === trip.traveller.id}
            aria-label={labels.highlight(trip.traveller.name)}
            onClick={() => onChoose(trip.traveller.id)}
          >
            <b>{labels.numbered(rank + 1, trip.traveller.name)}</b>
          </button>
          <span>{labels.between(trip.from?.name ?? null, trip.to.name)}</span>
          <span>{labels.dates(trip.departs_day, trip.arrives_day)}</span>
          <small>
            {trip.speed_kmh !== null && `${labels.speed(trip.speed_kmh)} · `}
            {labels.distance(trip.distance_km)}
          </small>
          {trip.aboard.length > 0 && (
            <>
              <b>{trip.people > 0 ? labels.aboard(trip.people) : labels.aboardThings}</b>
              {trip.aboard.map((one) => (
                <button type="button" key={one.entity.id} onClick={() => onEntity(one.entity.id)}>
                  {one.entity.name}
                  {one.headcount !== null && ` · ${labels.groupOf(one.headcount)}`}
                </button>
              ))}
            </>
          )}
        </section>
      ))}
      {quays.map((quay) => (
        <section key={quay.id}>
          <h2>{labels.quayOf(quay.name)}</h2>
          <div className="card">
            <button
              type="button"
              aria-expanded={openQuay === quay.id}
              onClick={() => onQuay(quay.id)}
            >
              {labels.ships(quay.ships.length)}
            </button>
            {openQuay === quay.id &&
              quay.ships.map((ship) => (
                <button type="button" key={ship.id} onClick={() => onEntity(ship.id)}>
                  {ship.name}
                </button>
              ))}
          </div>
        </section>
      ))}
      <h2>{labels.legend}</h2>
      <ul className="legend">
        <li className="done">{labels.legendDone}</li>
        <li className="left">{labels.legendLeft}</li>
        <li className="arrival">{labels.legendArrival}</li>
      </ul>
      <div className="card">
        <span>{labels.mapHint}</span>
        <small className="muted">{labels.notToScale}</small>
      </div>
    </aside>
  );
}
