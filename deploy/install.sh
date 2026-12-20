#!/bin/sh
# Installs or updates md-mesh's own node, which serves md-mesh's docs and its
# demo at https://md-mesh.maydaylabs.dev. Run it as root, from the folder it's
# staged in, which also holds the program (`cargo build --release -p
# md-mesh-node`), node.toml, the service, the nginx site, and the two meshes,
# docs/ and demo/. Running it again installs whatever is staged there now, and
# puts both meshes back as staged, so anything agents wrote to the demo goes.
#
# It touches only what it names: the md-mesh user, /usr/local/bin/md-mesh-node,
# /srv/md-mesh, the md-mesh-node service, and the nginx site for
# md-mesh.maydaylabs.dev. It never touches /srv/md-mesh/tokens.json.
set -eu
cd "$(dirname "$0")"

domain=md-mesh.maydaylabs.dev

# The site needs its certificate, which certbot gets first. Without it,
# nothing is changed.
if [ ! -e "/etc/letsencrypt/live/$domain/fullchain.pem" ]; then
    echo "install.sh: there's no certificate for $domain yet: get it with certbot first" >&2
    exit 1
fi

# The node's own user, which can't log in.
if ! id md-mesh >/dev/null 2>&1; then
    useradd --system --user-group --home-dir /srv/md-mesh --no-create-home --shell /usr/sbin/nologin md-mesh
fi

# The program, swapped in whole, so a running one is never written over.
install -o root -g root -m 755 md-mesh-node /usr/local/bin/md-mesh-node.new
mv /usr/local/bin/md-mesh-node.new /usr/local/bin/md-mesh-node

# Its folder, which only md-mesh can read: the settings and the two meshes.
install -d -o md-mesh -g md-mesh -m 700 /srv/md-mesh
install -o md-mesh -g md-mesh -m 600 node.toml /srv/md-mesh/node.toml
rsync -a --delete --chown=md-mesh:md-mesh docs/ /srv/md-mesh/docs/
rsync -a --delete --chown=md-mesh:md-mesh demo/ /srv/md-mesh/demo/

# The service, started now and at every boot.
install -o root -g root -m 644 md-mesh-node.service /etc/systemd/system/md-mesh-node.service
systemctl daemon-reload
systemctl enable md-mesh-node
systemctl restart md-mesh-node

# The nginx site. If nginx won't take it, the site goes back to how it was
# (or away, the first time), since a broken site would stop every site on
# this machine at nginx's next reload.
site=/etc/nginx/sites-available/$domain
enabled=/etc/nginx/sites-enabled/$domain
if [ -e "$site" ]; then
    cp -p "$site" "$site.before"
fi
install -o root -g root -m 644 nginx-site.conf "$site"
ln -sf "$site" "$enabled"
if ! nginx -t; then
    if [ -e "$site.before" ]; then
        mv "$site.before" "$site"
    else
        rm -f "$enabled" "$site"
    fi
    echo "install.sh: nginx -t failed, so the site is back as it was" >&2
    exit 1
fi
rm -f "$site.before"
systemctl reload nginx

systemctl --no-pager --lines=0 status md-mesh-node
