# Original RR car pack

`../cars/RR/ReverseRally.car` contains Marshal, Pip, Manta, Arrow, Bracken, Dune,
Vireo and Hammer. Each record includes an SD body and an embedded HD body.
The pack is independent of the original `Cars.car` and external collections.

## Authoring

`build-default-pack.mjs` is the editable source for SD geometry, wheel/head placement,
collision bounds and handling. The HD body of each car is the GLB beside it,
modelled by hand in Blender and packed byte for byte. With Node 18 or newer:

```sh
node assets/car-sources/build-default-pack.mjs
node assets/car-sources/build-default-pack.mjs --check
```

The first command replaces the generated `.car` and `rr-default.json`. The second
checks them without writing. Generation is an explicit authoring operation, never
a Cargo build or runtime dependency. Keep the script, the GLBs and the generated
files together in changes. Regeneration replaces manual edits to the generated
files; preserve editor experiments separately.
