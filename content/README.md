# content

Game data files (goods, recipes, jobs, needs, races), editable without touching Rust. Their
format is recorded with the code that reads them.
Loaded and checked by `crates/content`: an inconsistent file is refused at startup.

| File           | Holds                                                    |
| -------------- | -------------------------------------------------------- |
| `goods.toml`   | The names of the goods                                   |
| `recipes.toml` | What one batch uses and makes, and how many hours        |
| `system.toml`  | Places, deposits and their extraction, factories, ships  |
| `people.toml`  | Inhabitants, their sources, homes and workplaces         |
| `economy.toml` | Money and first prices at birth, first wage and tax      |
| `needs.toml`   | Needs, and the sources that give, remove or change them  |

Everything points to the others by name. An unknown name or key is refused.
