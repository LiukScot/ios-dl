# Homepage widget

one-dl shows its state on the Homepage dashboard (gethomepage.dev) through
Homepage's generic `customapi` widget, so no change to Homepage is needed.
Status: the endpoint is built; the dashboard entry is added with the install on
the owner's server ([roadmap](roadmap.md), phase 1, step 4).

## Contract

`GET /api/summary` answers JSON with these fields:

| Field | Meaning |
| --- | --- |
| `active` | Downloads running now, torrents included; a torrent that only seeds is not counted |
| `queued` | Downloads waiting |
| `failed` | Downloads that ended with an error and were not retried or removed |
| `speed` | Total download speed in bytes per second |

The fields are a public contract: renaming or removing one breaks every
dashboard that reads it.

## Homepage configuration

```yaml
- one-dl:
    href: https://<server>:<port>
    icon: mdi-download
    widget:
      type: customapi
      url: http://one-dl:8080/api/summary
      mappings:
        - field: active
          label: Active
        - field: queued
          label: Queued
        - field: speed
          label: Speed
          format: bytes
          suffix: /s
        - field: failed
          label: Failed
```
