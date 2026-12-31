## #9427 - A machine file loaded from any folder stays in the library

**Decided.** When the user loads a `.mch` with "Load other", or drops one on the desktop window, its path is kept in the user's
preferences (`LibraryPrefs::machine_files`, key `machineFiles`). The machine catalogue lists each kept file in every later session, and
the default machine can be one of them. A file that is new to the list is starred, as each other machine file that the user adds.

**Why.** The file was only mounted on the open document, so it left the library with that document. The stars and the default machine
are already kept by path in the same place.

**Dropped.** A copy of the file in the user machines folder. It needs a rule for two files of one name and for an original that is edited
and loaded again. The save there also refuses files that "Load other" accepts, and the document would mount a file that the user did not
choose.

**Limits.**

- A file that is moved or deleted has no row. Its path stays in the preferences, so a file on a removable drive is listed again.
- There is no action that takes a kept file off the list. The user can take its star off, or move the file.
- A file picked in the browser build has no path on disk and is kept for the session only. A path that is not UTF-8 is not kept.
- The MCP tool `load_machine` does not write the user's preferences.

**Cost to change later.** Small: one optional key. A change to copies would read the kept paths one time and copy the files.
