# Frequently asked questions

## How is DeBe related to RustGrid?

DeBe is a fork of [RustGrid](https://github.com/yisier/rustgrid), an open-source database client under the Apache 2.0 license. DeBe adds the features listed under **Only in DeBe** in this guide and takes fixes from RustGrid. It is not an official RustGrid build. Report problems with DeBe in the DeBe repository.

## Where can I download DeBe?

There are no ready-made builds yet. Build it from source with the steps in the repository's README.

## Can I bring my connections from another client?

Yes. **New Connection → Import Connections** reads RustGrid and DeBe `.rgc` files, Navicat `.ncx` files, DBX JSON files and IntelliJ / DataGrip data sources.

## Where is my data?

On your computer, in the folder shown under **Options → General → Storage location**. See [what each file holds](./settings.md#storage-location).

## Can I use MySQL 8 without TLS?

Yes. DeBe encrypts the password with the server's public key, even when **Use TLS/SSL** is off. The rest of the traffic is then not encrypted, and the server's identity is not checked, so use TLS on networks you do not control.

New MySQL connections use the **Preferred** mode, which turns on TLS whenever the server supports it.

## Why can't I edit a query result?

DeBe can only save a change when the result comes from one table. Results with joins or grouped rows are read-only. ClickHouse rows are always read-only.

## Why is a list or button missing?

The engine does not support it, or it needs an open database first. See [what works where](./engines.md#what-works-where).
