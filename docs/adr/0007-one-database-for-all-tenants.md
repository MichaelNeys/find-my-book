# 0007. One database for all tenants

- Status: accepted
- Date: 2026-11-29
- Replaces: the "one SQLite file per tenant" part of [0006](0006-generic-schema-tenant-labels.md)

## Context

The first design gave every tenant its own SQLite file: simple isolation, a backup per customer, and no shared write lock between customers. At the same time the data model already had a `tenant_id` on `building`, `item` and `route_profile`, which only makes sense in a shared database.

With one file per tenant, the server first has to find out which file a request belongs to. `GET /api/buildings/42/snapshot` says nothing about the tenant, so that needs either a separate central database (building 42 -> tenant 7) or the tenant in every URL and QR code. Migrations would also have to run on every file, and the compile-time checks of `sqlx` need one database to check against.

## Decision

Use **one SQLite database** (`data/fmx.sqlite`) for all tenants. Every table belongs to a tenant, directly through `tenant_id` or through its building, and every query is scoped to one tenant. The server finds the database through `DATABASE_URL`.

## Alternatives considered

| Option | Why not |
| --- | --- |
| One SQLite file per tenant, plus a central database that maps buildings to tenants | Two kinds of database, migrations per file, and an extra lookup on every request. The benefits (separate backups, no shared write lock) do not matter for a demonstration with a few tenants. |
| One file per tenant, with the tenant in the URL (`/api/t/{tenant}/buildings/42`) | Longer URLs and QR codes, and the tenant becomes part of every link that is printed |

## Consequences

- One migration run, one `DATABASE_URL`, and `sqlx` checks every query against that schema.
- Tenant isolation depends on the queries: every query MUST filter on the tenant. This is checked in code review and with tests once the API has more than one tenant.
- All tenants share SQLite's single writer. In WAL mode readers never wait, and the editor writes little, so this is not a bottleneck at this scale.
- Splitting per tenant later stays possible: every row already belongs to a tenant, so a tenant's data can be copied into its own file.
