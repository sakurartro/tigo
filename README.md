# tigo (this is getting old!)

tigo (this is getting old) - schedule deletion of any files without fear of breaking your codebase.

[install](#install)

we’ve all downloaded random shit we completely forgot about, with `tigo` you can save your disk space, without fear of `rm -rf` ing important files. before deleting tigo automatically scans for references in current working directory, nearest git repository or any specific directory you set up in the ```tigo.toml```

## install

### pypi (recommended)

using `uv`:
```bash
uv tool install tigo
```

using `pipx`:
```bash
pipx install tigo
```
