# Seatbelt

Is this Mac's own protection on, and what is open? Most Macs run no security product, but macOS brings
its own protections and its own ways in, and nobody sees in one place which are on. Seatbelt asks
macOS's own tools and says what they answered: a list of facts, each with what it means. Never a score.

Part of the [Patina](https://github.com/7ucardie/Patina) suite. Rust, for macOS. For now a command
line; the window and the place in Patina come later ([docs/DESIGN.md](docs/DESIGN.md)).

```
$ seatbelt-cli
off  Disk encryption (FileVault)          The disk is not encrypted: whoever holds this Mac can read its files.
off  Firewall                             Any app that listens can be reached from the network this Mac is on.
off  Firewall stealth mode                This Mac answers probes such as ping, so it can be found on a network.
on   Gatekeeper                           Apps are checked for a known developer and for notarization before they first open.
off  System Integrity Protection          The system's own files and processes can be changed by anything running as root.
off  Automatic macOS updates              macOS updates wait until someone installs them.
off  Security responses and system files  Urgent security fixes wait for the next update someone installs.
on   Remote Login (ssh)                   Anyone who can reach this Mac and has an account's password or key can log in.
off  Screen Sharing                       The screen cannot be reached from another computer through macOS.
off  File Sharing                         No folder is shared through macOS.
off  Remote Apple Events                  Apps on other computers cannot send commands to apps here.
off  Guest account                        Nobody can log in without an account.
on   Automatic login                      This Mac starts up logged in as runner, without asking for a password.
on   Administrators                       One account can change anything on this Mac: runner.
off  Remote-control and tunnel apps       None of the ones Seatbelt knows is in Applications.
```

That is a GitHub Actions runner, a Mac set up to be driven from outside. `seatbelt-cli --json` gives the
same as JSON, each fact with its `id`, `state` (`on`, `off` or `unknown`), the sentence, and where in
System Settings it is changed.

## Install

```sh
cargo install --git https://github.com/7ucardie/Seatbelt
```

## What it asks

All as the user who runs it, with no administrator's password.

| Fact | From |
| --- | --- |
| Disk encryption (FileVault) | `fdesetup status` |
| Firewall, stealth mode | `socketfilterfw --getglobalstate`, `--getstealthmode` |
| Gatekeeper | `spctl --status` |
| System Integrity Protection | `csrutil status` |
| Automatic macOS updates, security responses | `defaults read /Library/Preferences/com.apple.SoftwareUpdate` |
| Remote Login, Screen Sharing, File Sharing, Remote Apple Events | `launchctl print-disabled system` |
| Guest account, automatic login | `defaults read /Library/Preferences/com.apple.loginwindow` |
| Administrators | `dscl . -read /Groups/admin GroupMembership` |
| Remote-control and tunnel apps | the names in /Applications |

## What it never does

- Change a setting. A fact names the place in System Settings; changing it is yours.
- Reach the network, or leave anything running.
- Call something safe that it could not read. A tool that is missing, or an answer this version does
  not know, is `?` in the table and `unknown` in the JSON.
- Give a score or a color for the whole Mac. "On" is not "good": Remote Login on is a way in,
  FileVault on is a protection. The sentence says which.

## Not yet

Remote Management and AirDrop; the links to Relay, Redline and Ignition; a window; a release.

## License

MIT.
