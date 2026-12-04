# `Version.txt` of a game server

Status: `verified` on one file (server 1.1.02.0, 393 bytes). Other server versions were not seen.

A text file in the `server` folder of the server package (`Allods_Server/server/Version.txt`, client 1.1 server). It is the output of `svn info` with a title and the server version in front, lines end with a space and `CR LF`:

```
Version Info File
Server Version = 1.1.02.0
Revision = 168362
Path: .
URL: svn://vault/a1/tags/RC_1.1.02/game/data
Repository Root: svn://vault/a1
Repository UUID: c1782ebb-651d-0410-83fb-84aed3f5d3b4
Revision: 168362
Node Kind: directory
Schedule: normal
Last Changed Author: qasysuser
Last Changed Rev: 168362
Last Changed Date: 2010-06-03 22:54:08 +0400 (Чт, 03 июн 2010)
```

The day and month names in the last line are in cp1251, not UTF-8; the reader does not use them. The version and the revision are the same as in the `.rev` file of client 1.1.02.0 (`168362.rev`).

## What the app reads

`Session::server_version` looks for `Version.txt` in the opened folder, in its `server` folder, in the same two places one or two folders above, and one folder below (opening the folder that holds `Allods_Server`). The file counts only when it has a `Server Version` line and is not larger than 64 KiB. The status bar then shows `Server data: 1.1.02.0 (r168362, 2010-06-03)`. A `.rev` file next to the data has priority over it. The reader is the same code as for `.rev` files (`parse_build_info`; the key `Server Version` marks the server).

The rest of the server package (`game`, `server_bin`, `vendors`, `www`, `PHP_MYSQL`, the 117 000 database files) is not read: only `Version.txt` was available.
