# SHIORI Privacy Principles

## Philosophy

SHIORI is designed as a local-first desktop application. The user's mod catalogue, collection metadata, source references, and local assets belong to the user. Core product functionality must not depend on a cloud service.

## Local ownership

The user controls the local catalog database, physical asset storage directory, imported files, game profiles, collections, mod descriptions, tags, source URLs, and application preferences. SHIORI must not silently transfer ownership or control of these resources to a remote service.

## Accounts and subscriptions

The core application must not require registration, an online account, a subscription, cloud storage, or a remote authorization service to browse a local library.

## Network access

Network access is optional and limited to user-requested external functionality, such as retrieving metadata from supported providers or opening a source URL. Core library browsing, local catalog management, and local asset access remain available offline.

## External providers

Provider integrations must use supported APIs, respect authentication and rate limits, follow provider terms, bound response sizes, avoid unnecessary requests, preserve manually entered metadata, and fail without damaging local data. The user must understand when an external provider is contacted.

## Local files

Local mod archives and files must not be uploaded automatically. SHIORI must not send file contents, filenames, or private collection metadata to an external service unless the user explicitly requests a clearly disclosed feature that requires it.

## Telemetry and diagnostics

Hidden telemetry and behavioral analytics are not part of the product requirements. Diagnostics remain local by default. Any future diagnostic export must be user-initiated and inspectable before sharing.

## Credentials

External provider credentials, where needed, must be stored using appropriate operating-system facilities. They must not be included in mod metadata, ordinary logs, error messages, or diagnostic exports.

## User control

Users should be able to work offline, choose local storage, inspect stored data, export or back up catalog information, disconnect optional providers, remove provider credentials, and explicitly remove local application data.

## Verification

Privacy statements describe product requirements. They must be checked against the actual implementation before being presented as runtime guarantees.
