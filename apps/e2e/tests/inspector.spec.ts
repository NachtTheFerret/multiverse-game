import { expect, test } from "@playwright/test";
import type { WebSocketRoute } from "@playwright/test";

test("opens Aria and reads her piety with its reason", async ({ page }) => {
  await page.goto("/");

  await page.getByRole("button", { name: /^Aria/ }).click();
  await page.getByRole("button", { name: /^Piété 40/ }).click();

  const why = page.getByRole("complementary");
  await expect(why.getByText("Ville d'essai (profil Ville) : 40")).toBeVisible();
  await expect(why.getByRole("listitem").nth(2)).toContainText("✓");
  await expect(why.getByRole("listitem").nth(3)).toContainText("pas consultée");
  await expect(page.getByRole("button", { name: /^Agilité 12/ })).toBeVisible();
});

test("follows the link to where she lives", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /^Aria/ }).click();

  await page.getByRole("button", { name: "Ville d'essai", exact: true }).click();

  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Ville d'essai");
});

test("shows a place only the properties of its type", async ({ page }) => {
  await page.goto("/");

  await page
    .getByRole("navigation")
    .getByRole("button", { name: /^Quartier d'essai/ })
    .click();

  await expect(page.getByRole("button", { name: /^Piété 40/ })).toBeVisible();
  await expect(
    page.getByRole("button", { name: /^(Agilité|Colère|Robustesse|Vigueur)/ }),
  ).toHaveCount(0);
  // The one bodily number a place has: the largest ship it takes.
  await expect(page.getByRole("button", { name: /^Taille accueillie/ })).toBeVisible();
});

test("says when no entity has the name searched", async ({ page }) => {
  await page.goto("/");

  await page.getByRole("searchbox").fill("zorg");

  await expect(page.getByText("Aucune entité ne s'appelle « zorg ».")).toBeVisible();
});

test("keeps what it showed when the server goes away, and comes back", async ({ page }) => {
  const sockets: WebSocketRoute[] = [];
  await page.routeWebSocket("**/ws", (socket) => {
    socket.connectToServer();
    sockets.push(socket);
  });
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Aria");

  await sockets.at(-1)?.close();

  await expect(page.getByRole("alert")).toContainText("datent du jour 1");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Aria");
  await page.getByRole("button", { name: "Réessayer" }).click();
  await expect(page.getByText(/(^|\s)connecté$/)).toBeVisible();
  expect(sockets.length).toBeGreaterThan(1);
});

test("reads nothing from a server of another version, even once it closes", async ({ page }) => {
  await page.routeWebSocket("**/ws", async (socket) => {
    socket.send(JSON.stringify({ type: "hello", protocol: 0, day: 1 }));
    await socket.close();
  });

  await page.goto("/");

  await expect(page.getByRole("alert")).toContainText("pas de la même version");
});

test("lets the days go by and shows what pushes anger, its curve and what it set off", async ({
  page,
}) => {
  await page.goto("/");
  await page.getByRole("button", { name: /^Bo/ }).click();
  await page.getByRole("button", { name: /^Colère/ }).click();
  const why = page.getByRole("complementary");
  await expect(why.getByRole("heading", { name: "Ce qui la pousse" })).toBeVisible();
  await expect(why.getByText("Militarisme · Quartier d'essai")).toBeVisible();

  await page.getByRole("button", { name: "+1 jour" }).click();
  await expect(page.getByText("Monde d'essai · jour 2")).toBeVisible();
  await page.getByRole("button", { name: "10 jours/s" }).click();
  await expect(page.getByRole("cell", { name: /^Coup de colère · Bo/ }).first()).toBeVisible({
    timeout: 20_000,
  });
  await page.getByRole("button", { name: "⏸ Pause" }).click();

  await expect(page.getByRole("img", { name: /^Colère sur \d+ jours/ })).toBeVisible();
  await expect(page.getByRole("button", { name: "⏸ Pause" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("shows how the members of a group differ on a bar", async ({ page }) => {
  await page.goto("/");

  await page.getByRole("button", { name: /^Habitants du quartier/ }).click();
  await page.getByRole("button", { name: /^Colère/ }).click();

  await expect(page.getByText("2 000 membres")).toBeVisible();
  await expect(page.getByRole("img", { name: /^Colère, membres par segment/ })).toBeVisible();
  const why = page.getByRole("complementary");
  await expect(why.getByRole("heading", { name: /^Tempéraments/ })).toBeVisible();
  await expect(why.getByRole("heading", { name: "Scission" })).toBeVisible();
  await expect(why.getByText("Non : cette barre ne coupe pas les groupes.")).toBeVisible();
});

test("shows the map of the system and opens what is clicked", async ({ page }) => {
  await page.goto("/");

  await page.getByRole("button", { name: "Carte" }).click();
  await page.getByRole("button", { name: "Planète d'essai", exact: true }).click();

  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Planète d'essai");
});

const atStart = (body: string) => ({ body, turn: 0 });

test("brings one way forward and lists the ships at a quay", async ({ page }) => {
  // The world has moved on by now: the map is given one way and one ship at rest to show.
  await page.routeWebSocket("**/ws", (socket) => {
    const server = socket.connectToServer();
    server.onMessage((data) => {
      const message: {
        map?: { bodies: { id: string; name: string }[]; trips: unknown[]; ships: unknown[] };
      } = JSON.parse(String(data));
      const [from, to] = message.map?.bodies ?? [];
      if (message.map && from && to) {
        const link = { id: "0", name: "Sonde" };
        message.map.trips = [
          {
            traveller: link,
            from,
            to,
            start: atStart(from.id),
            end: atStart(to.id),
            departs_day: 1,
            arrives_day: 9,
            percent: 50,
            distance_km: 1,
            path: [],
            now: null,
            speed_kmh: null,
            people: 0,
            aboard: [],
          },
        ];
        message.map.ships = [{ ship: { id: "1", name: "Barge" }, at: from.id }];
      }
      socket.send(JSON.stringify(message));
    });
  });
  await page.goto("/");
  await page.getByRole("button", { name: "Carte" }).click();

  const forward = page.getByRole("button", { name: "Mettre en avant : Sonde" });
  await forward.click();
  await expect(forward).toHaveAttribute("aria-pressed", "true");

  await expect(page.getByRole("button", { name: "Barge" })).toHaveCount(0);
  await page.getByRole("button", { name: /^1 à quai/ }).click();
  await expect(page.getByRole("button", { name: "Barge" })).toBeVisible();
});
