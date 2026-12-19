# persistence

This crate handles writing, loading and migrating save files.

`data` contains a complete copy of all relevant components and resources which need to be persisted. Breaking changes in
the data structure require a new version of the affected struct to be created, which will allow us to migrate savegames
from older versions to the latest format.

`from_impl` contains all `From<T>` implementations to convert GameData into the latest save data format.

The exact inner workings will need to be figured out once we actually got save data worth migrating.