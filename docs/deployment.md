# Deployment — Docker / Podman

Keep application source in this repository and host-specific service definitions, release records and ingress settings in a separate infrastructure repository. Deploy reviewed, digest-pinned images explicitly; building or publishing an image does not deploy it.

**No server deployment, DNS change or infrastructure-repository edit is performed by building this project.** The public hostname/ingress route must be approved before installing the service.

## Build and verify

```sh
podman build --format docker -f Containerfile -t localhost/openhoot:dev .
podman run -d --name openhoot-smoke \
  -p 127.0.0.1:8090:8080 \
  --read-only --cap-drop=all --security-opt=no-new-privileges \
  --pids-limit=128 --memory=512m localhost/openhoot:dev
curl --fail http://127.0.0.1:8090/health/ready
podman healthcheck run openhoot-smoke
podman stop openhoot-smoke
podman rm openhoot-smoke
```

Docker users substitute `docker`, omit `--format docker` and pass `-f Containerfile`. `--format docker` preserves image health-check metadata under Podman (its default OCI output drops Docker's health-check extension). Both formats run on Docker/Podman; the Quadlet template independently supplies an explicit health command. CI builds `linux/amd64` and `linux/arm64` into a single GHCR image index after all tests pass, tagging the full commit SHA and version tags. QEMU emulates ARM64 builds; the local x86-64 build does not verify ARM hardware.

To move a locally built image without a registry:

```sh
podman save --format oci-archive -o openhoot.oci.tar localhost/openhoot:dev
```

Transfer the archive over an authenticated connection, verify its SHA-256 checksum on the destination and load it with `podman load -i openhoot.oci.tar` as the deployment user. OCI conversion can change the image configuration ID and omit Docker health metadata; record the imported image ID and manifest digest, and configure health checks explicitly. Prefer registry deployment by reviewed digest for production.

## Rootless Podman with Quadlet

Before installation:

1. Choose the canonical hostname and configure HTTPS ingress, DNS and firewall policy in the infrastructure repository.
2. Create or choose a dedicated, unprivileged deployment account. Verify rootless Podman and its user systemd instance. If startup without an interactive login is required, review enabling lingering for that account; do not assume reboot startup works until tested.
3. Review the exact application revision, CI results and image digest. If GHCR is private, provision a narrowly scoped pull credential outside Git; never copy a developer's personal SSH key or forward their agent.
4. Review/copy [`deploy/openhoot.container.example`](../deploy/openhoot.container.example) into the infrastructure repository's service definition. Replace the digest and `PUBLIC_ORIGIN` placeholders. Confirm port 8090 is available; it is a proposal, not a reserved port.
5. Install the reviewed unit under the deployment account at `~/.config/containers/systemd/openhoot.container`, not a symlink into a writable checkout. Keep release archives and operational state outside the checkout.

From an authenticated deployment-user session, the operator can then run:

```sh
podman pull ghcr.io/r0ssing/openhoot@sha256:APPROVED_DIGEST
systemctl --user daemon-reload
systemctl --user start openhoot.service
systemctl --user status openhoot.service
curl --fail http://127.0.0.1:8090/health/ready
journalctl --user -u openhoot.service --since today
```

Quadlet's `[Install] WantedBy=default.target` supplies startup wiring; do not `enable` the generated transient service as though it were a regular unit. Verify startup after reboot with the infrastructure runbook.

## Reverse proxy

Host-side Caddy example (only after the hostname and ingress model are approved):

```caddyfile
quiz.example.org {
    reverse_proxy 127.0.0.1:8090
}
```

Caddy supports WebSocket upgrades by default. Containerised ingress needs an explicitly reviewed network path instead of assuming its loopback reaches the host. With another proxy, preserve `Host`, pass WebSocket upgrades, disable WebSocket buffering and permit long-lived connections.

Set `PUBLIC_ORIGIN=https://quiz.example.org` (no path or trailing slash). It controls the accepted WebSocket browser Origin; it does not configure DNS, bind addresses or TLS. The application does not trust `X-Forwarded-For`. Apply per-client connection/join abuse limits at ingress; app limits aggregate all traffic behind a single proxy address. Do not log request bodies or authentication payloads.

Never expose port 8090 publicly as a shortcut around ingress. The template binds it to loopback and drops all Linux capabilities. No database or application data volume is required.

## Acceptance, updates and rollback

- Check readiness and the image health check, then load the public HTTPS page.
- Complete a game with a host and two phones, including QR joining, one player network interruption, a host refresh and the final podium.
- Optionally run browser acceptance tests against the deployed origin: `OPENHOOT_BASE_URL=https://quiz.example.org npm run test:e2e` inside `frontend`. This creates and ends temporary test games; it does not start a local backend.
- Verify Origin rejection, public WebSocket connectivity and projection/mobile readability.
- Confirm the service runs rootless/non-root, listens only on intended interfaces and starts after reboot.
- Schedule updates between games. Change the installed unit to a newly reviewed digest, pull, reload and restart explicitly.
- Roll back by restoring the previous reviewed digest and restarting. **Neither upgrades nor rollbacks preserve active games.** There is no game data to restore; credentials expire with their in-memory session.
- SIGTERM closes games gracefully. Shutdown/replacement still ends every active quiz; do not promise seamless rolling upgrades.
