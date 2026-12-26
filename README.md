<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/banner-dark-theme.svg">
    <img src="logo/banner-light-theme.svg" alt="dbdcx" width="180">
  </picture>
</p>
<p align="center"><strong>MobiData BW: Parking and Charging</strong></p>

---

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. Parking sites with their free places, mostly in
Baden-Württemberg, and charge points for cars in Germany, from MobiData BW. [More](docs/mobidata-bw.md).

```sql
SELECT * FROM mobidata_parking_sites('CAR') LIMIT 10
```

```sh
bazel build //:mobidata-bw   # bazel-bin/mobidata-bw.wasm
bazel test //...
```

`dbdcx.yaml` declares the extension. A tag `v<version>` publishes a signed release, with the workflow of the SDK.
