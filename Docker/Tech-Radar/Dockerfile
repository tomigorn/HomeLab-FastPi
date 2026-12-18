FROM node:22-alpine AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY builder-package.json builder-lock.json ./
# the package builds in .techradar and runs npm install there; seed it with the patched manifest + lockfile and npm ci
RUN cp -r node_modules/aoe_technology_radar .techradar \
 && cp builder-package.json .techradar/package.json \
 && cp builder-lock.json .techradar/package-lock.json \
 && (cd .techradar && npm ci) \
 && printf '%s' "$(sha256sum package.json | cut -d' ' -f1)" > .techradar/hash
# dots are 12 px (blipSize); the package wants 20 px apart and gives up after 150 tries in a crowded ring, so 14 px keeps them apart without giving up
RUN sed -i 's/minDistance: number = 20/minDistance: number = 14/' .techradar/scripts/positioner.ts && grep -q 'minDistance: number = 14' .techradar/scripts/positioner.ts
COPY config.json about.md custom.css ./
COPY public ./public
COPY radar ./radar
RUN npm run build

FROM caddy:alpine
RUN apk upgrade --no-cache
COPY --from=build /app/build /srv
COPY Caddyfile /etc/caddy/Caddyfile
