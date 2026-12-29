import { useState } from "react";

import type { EntitySummary } from "#src/generated/protocol";
import { labels } from "#src/labels";

type Props = {
  entities: EntitySummary[];
  selected: string | undefined;
  onSelect: (id: string) => void;
};

/** Every entity, by name, with a search. */
export function EntityList({ entities, selected, onSelect }: Props) {
  const [query, setQuery] = useState("");
  const wanted = query.trim().toLocaleLowerCase();
  const found = entities
    .filter((entity) => entity.name.toLocaleLowerCase().includes(wanted))
    .toSorted((a, b) => a.name.localeCompare(b.name));

  return (
    <nav>
      <input
        type="search"
        aria-label={labels.search}
        placeholder={labels.search}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      {found.map((entity) => (
        <button
          type="button"
          key={entity.id}
          className={entity.id === selected ? "item selected" : "item"}
          aria-current={entity.id === selected}
          onClick={() => onSelect(entity.id)}
        >
          {entity.name}
          <small>
            {entity.headcount === null ? entity.kind : labels.groupOf(entity.headcount)} ·{" "}
            {entity.profile}
          </small>
        </button>
      ))}
      {found.length === 0 && <p>{labels.noResult(query.trim())}</p>}
    </nav>
  );
}
