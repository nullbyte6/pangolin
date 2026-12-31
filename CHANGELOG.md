# Changelog

## [0.1.0] - 2026-12-31

- Add the sandbox as a library that other programs can use
- Update the dependencies of the interface to the cli feature, so the library does not build them

## [0.1.0] - 2026-12-26

- Add ratatui dependency
- Add modular tui base with screens and components
- Update code style with explicit types and direct imports
- Add windows sandbox with appcontainer and job object
- Add run command to execute programs in the sandbox
- Add workspace option to share one folder with the sandbox
- Add cleanup of permissions when a command is interrupted
- Add private terminal for interactive commands in the sandbox
- Add read option to share folders without write access
- Add lock to change folder permissions safely from several processes
- Fix exit code when a command deletes its shared folder
- Add persistent profiles in the .pg folder
- Update profiles to encrypted files in the .pangolin folder
- Add password to profiles
- Add passwd command to change the password of a profile
- Add sandbox launcher and embedded sessions to the tui
- Add change password screen to the tui
- Update session header to show only the workspace folder
- Fix unnecessary redraws of the tui when no program is running
- Add command palette to the tui
- Add project configuration in the pangolin.toml file
- Add approval of the project permissions before using them
- Add project configuration to the tui
- Fix unclear error when a shared folder belongs to another account
- Add environment variables to the project configuration
- Add readme with commands, keybinds and use cases
