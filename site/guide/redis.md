# Redis

DeBe shows a Redis server as numbered databases, with keys grouped by the text before the first `:`.

![Keys in db0, grouped by prefix](./assets/en/redis-keys.png)

## Find a key

- Open a database to see all its keys, or expand it to pick one group.
- **Search Key** filters the list by name. Click a header to sort by type, TTL or memory.
- The list loads up to 1,000 keys. Raise the key limit in the connection settings to see more.

A TTL of `-1` means the key never expires.

## Read and change a value

Double-click a key to open it.

![A string key that holds JSON](./assets/en/redis-string.png)

Text values switch between **RAW** and **JSON**. The JSON view is formatted and read-only, so edit in RAW. Saving keeps the key's TTL.

![A hash key](./assets/en/redis-hash.png)

Hashes, lists, sets and sorted sets open as a table. Add or edit rows, then click **Save Changes**; **Delete Selected** removes rows. Redis deletes a key when its last member is gone.

Streams and ReJSON values can only be read.

## Create, expire and delete

Use **New Key**, **Set TTL** and **Delete** in the toolbar.

## Run commands

A query tab runs one Redis command per line and shows one result for each. Commands that would disturb the shared connection are refused: `SELECT`, `AUTH`, `MULTI`, blocking commands and `SHUTDOWN`.

## Versions

DeBe works with Redis 2.8 and later. Memory sizes need 4.0, streams need 5.0 and ACL logins need 6.0.
