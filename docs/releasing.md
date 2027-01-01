# Releasing an update

Installed systems accept only releases signed with the project's release key. The private key must never be on an installed system, in this repository or in CI.

## Once: create the key

On the maintainer's own machine:

```bash
halal-microservices -generate-update-key ~/halal-release.key > infrastructure/update.pub
```

Keep `halal-release.key` offline and backed up. Commit `infrastructure/update.pub`; the ISO build installs it as `/etc/halal-os/update.pub`. An ISO built without it refuses every update.

## Each release

1. Raise `version` in `package.json` and push the tag `v<version>`. The ISO workflow attaches `halal-os-<version>-update.tar.gz` to the GitHub release.
2. Download that file and sign it:

   ```bash
   halal-microservices -sign-release halal-os-2.1.0-update.tar.gz -key ~/halal-release.key -release-version 2.1.0 > halal-release.json
   ```

3. Attach `halal-release.json` to the same GitHub release. Systems read it from `releases/latest/download/halal-release.json`; set `HALAL_UPDATE_URL` in `halal-microservices.service` to use another address.

## What an installed system does

`halal-microservices` downloads the release as user `halal` and starts `halal-update@<version>.service`. That root unit verifies the signature and SHA-256 again, refuses older versions, unpacks to `/opt/halal-os/releases/<version>` and switches the link `/opt/halal-os/current`. If a service does not stay up, it goes back by itself. `halal-update-rollback.service` returns to the previous release on request.

Debian's own security updates are installed daily by `unattended-upgrades`.
