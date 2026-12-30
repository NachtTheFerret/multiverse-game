import { useCallback, useEffect, useRef, useState } from "react";

import { PROTOCOL_VERSION } from "#src/generated/protocol";
import type {
  ClientMessage,
  EntitySummary,
  EntityView,
  MapView,
  Pace,
  ServerMessage,
} from "#src/generated/protocol";

/** The connection to the server and the last thing it showed. */
export type WorldState = {
  status: "loading" | "connected" | "unreachable" | "outdated";
  day: number | null;
  entities: EntitySummary[];
  view: EntityView | null;
  /** The map, while it is asked for. */
  map: MapView | null;
  pace: Pace;
  /** A day failed: time is stopped until it is asked to go again. */
  stopped: boolean;
};

const EMPTY: WorldState = {
  status: "loading",
  day: null,
  entities: [],
  view: null,
  map: null,
  pace: "paused",
  stopped: false,
};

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

  const send = useCallback((message: ClientMessage) => {
    if (socket.current?.readyState === WebSocket.OPEN) {
      socket.current.send(JSON.stringify(message));
    }
  }, []);

  const shown = useRef<number | null>(null);

  const watch = useCallback(
    (entity: string | null) => {
      watched.current = entity;
      send({ type: "watch", entity, map: shown.current });
    },
    [send],
  );

  // The system last looked at, to come back to.
  const lastSystem = useRef(0);

  const showMap = useCallback(
    (system: number | null) => {
      shown.current = system;
      if (system === null) setState((old) => ({ ...old, map: null }));
      else lastSystem.current = system;
      watch(watched.current);
    },
    [watch],
  );

  const openMap = useCallback(() => showMap(lastSystem.current), [showMap]);

  const setPace = useCallback(
    (pace: Pace) => {
      setState((old) => ({ ...old, stopped: false }));
      send({ type: "set_pace", pace });
    },
    [send],
  );

  const step = useCallback(() => {
    setState((old) => ({ ...old, stopped: false }));
    send({ type: "step" });
  }, [send]);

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
        setState((old) => ({ ...old, status, day: message.day, stopped: false }));
        if (!outdated) watch(watched.current);
      } else if (message.type === "snapshot") {
        const { day, pace, entities, view, map } = message;
        setState((old) => ({
          ...old,
          day,
          pace,
          entities,
          view: view ?? old.view,
          // A map no longer asked for may still be on its way.
          map: shown.current === null ? null : (map ?? old.map),
        }));
        const first = entities.toSorted((a, b) => a.name.localeCompare(b.name))[0];
        if (!view && first) watch(first.id);
      } else if (message.code === "day_failed") {
        setState((old) => ({ ...old, stopped: true }));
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

  return { ...state, watch, showMap, openMap, retry, setPace, step };
}
