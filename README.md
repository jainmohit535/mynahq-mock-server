![CI](https://github.com/jainmohit535/mynahq-mock-server/actions/workflows/ci.yml/badge.svg)

# Mynahq

Mock APIs that mimic real systems — powered by OpenAPI

Mynahq is a lightweight API mock server that simulates real backend behavior using simple YAML configs or OpenAPI specs.

Inspired by the mynah bird — known for mimicking sounds — Mynahq mimics APIs for development and testing.

## Features

- ✅ YAML-based mock server
- ✅ Path params (`/users/:id`)
- ✅ Query matching
- ✅ Header matching
- ✅ Body matching
- ✅ Template variables (`{{params}}`, `{{query}}`, `{{body}}`)
- ✅ OpenAPI import (3.0.x)
- ✅ Hot reload (`--watch`)
- ✅ Request logging
- ✅ Response delay simulation
- ✅ Scenario switching

## Getting Started

```bash
cargo build
cargo run -- init
cargo run -- validate mock.yaml
cargo run -- routes mock.yaml
cargo run -- serve mock.yaml --watch
```

Or run the included example:

```bash
cargo run -- serve examples/simple.yaml
```

### Test the API

```bash
curl http://127.0.0.1:3000/health
curl http://127.0.0.1:3000/users
curl http://127.0.0.1:3000/users/42
curl "http://127.0.0.1:3000/search?q=rust"
```

Run a scenario:

```bash
cargo run -- serve examples/simple.yaml --scenario payment-success
curl http://127.0.0.1:3000/payment/status/TXN123
```

## CLI Commands

````bash
mynahq serve <file>        # start mock server
mynahq validate <file>     # validate config
mynahq routes <file>       # list routes
mynahq init               # generate sample config
mynahq import <file>      # import OpenAPI


## Config example

```yaml
server:
  host: 127.0.0.1
  port: 3000
  cors: true

routes:
  - method: GET
    path: /users/:id
    response:
      status: 200
      body:
        id: "{{params.id}}"
        name: "User {{params.id}}"
````

## OpenAPI import

Generate a Mynahq config from an OpenAPI YAML/JSON file:

```bash
cargo run -- import examples/openapi.yaml --out generated-mock.yaml
```

## Why Mynahq?

- Develop frontend without backend dependencies
- Simulate real APIs quickly
- Test different API scenarios easily
- Replace complex mock setups with simple YAML

---

## License

MIT

```

```
