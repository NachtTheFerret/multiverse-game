import { useCallback, useEffect, useRef, useState } from "react";

import { PROTOCOL_VERSION } from "#src/generated/protocol";
import type {
  ClientMessage,
  EntitySummary,
  EntityView,
  ServerMessage,
} from "#src/generated/protocol";

/** The connection to the server and the last thing it showed. */
export type WorldState = {
  status: "loading" | "connected" | "unreachable" | "outdated";
  day: number | null;
  entities: EntitySummary[];
  view: EntityView | null;
};

const EMPTY: WorldState = { status: "loading", day: null, entities: [], view: null };

// Our own server writes the messages, from the types this file imports: only the frame is checked.
function isServerMessage(data: unknown): data is ServerMessage {
  return typeof data === "object" && data !== null && "type" in data;
}

/** Watches the world through the server. What was shown stays when the server goes away. */
export function useWorld() {
  const [state, setState] = useState<WorldState>(EMPTY);
  const [attempt, setAttempt] = useState(0);
  const socket = useRef<WebSocket | null>(null);
  const watched = useRef<string | null>(null);

  const watch = useCallback((entity: string | null) => {
    watched.current = entity;
    const message: ClientMessage = { type: "watch", entity };
    if (socket.current?.readyState === WebSocket.OPEN) {
      socket.current.send(JSON.stringify(message));
    }
  }, []);

  useEffect(() => {
    const scheme = window.location.protocol === "https:" ? "wss" : "ws";
    const opened = new WebSocket(`${scheme}://${window.location.host}/ws`);
    socket.current = opened;
    let left = false;
    // Messages of another version have another shape: nothing of theirs is read or shown.
    let outdated = false;
    opened.addEventListener("message", (event) => {
      const message: unknown = JSON.parse(String(event.data));
      if (!isServerMessage(message) || outdated) return;
      if (message.type === "hello") {
        outdated = message.protocol !== PROTOCOL_VERSION;
        const status = outdated ? "outdated" : "connected";
        setState((old) => ({ ...old, status, day: message.day }));
        if (!outdated) watch(watched.current);
      } else if (message.type === "snapshot") {
        const { day, entities, view } = message;
        setState((old) => ({ ...old, day, entities, view: view ?? old.view }));
        const first = entities.toSorted((a, b) => a.name.localeCompare(b.name))[0];
        if (!view && first) watch(first.id);
      } else if (message.code === "unknown_entity") {
        // The world no longer holds it: start over from the list.
        setState((old) => ({ ...old, view: null }));
        watch(null);
      }
    });
    opened.addEventListener("close", () => {
      if (!left && !outdated) setState((old) => ({ ...old, status: "unreachable" }));
    });
    return () => {
      left = true;
      opened.close();
    };
  }, [attempt, watch]);

  const retry = useCallback(() => {
    setState((old) => ({ ...old, status: "loading" }));
    setAttempt((old) => old + 1);
  }, []);

  return { ...state, watch, retry };
}
