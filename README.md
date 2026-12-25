<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/banner-dark-theme.svg">
    <img src="logo/banner-light-theme.svg" alt="dbdcx" width="180">
  </picture>
</p>
<p align="center"><strong>ENTSOG: European Gas Network</strong></p>

---

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The daily flows and capacities at the points of the
European gas network, and the points that connect it, from the Transparency Platform of ENTSOG. [More](docs/entsog.md).

```sql
SELECT * FROM entsog_operational_data('2026-12-01', '2026-12-01') LIMIT 10
```

```sh
bazel build //:entsog   # bazel-bin/entsog.wasm
bazel test //...
```

`dbdcx.yaml` declares the extension. A tag `v<version>` publishes a signed release, with the workflow of the SDK.
