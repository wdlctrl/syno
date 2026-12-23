# Marca do syno

O "s" em duas metades que não se tocam, o PC e o celular, ligadas pelo ponto. Segue a mesma regra do Akoue e do Hodie: fundo preto, inicial em `#F2F2F2` e um único ponto `#FF5500` com uma função.

- `syno-icone.svg`: ícone do app.
- `syno-bandeja.svg`: símbolo maior no quadro, para a bandeja.
- `syno-simbolo.svg` e `syno-simbolo-escuro.svg`: sem fundo, para fundo escuro e claro.
- `alternativas/`: versões avaliadas em dezembro de 2026 e guardadas para o futuro, mais o ícone antigo.

## Gerar os ícones do desktop

Em `desktop/`:

```bash
npx tauri icon ../marca/syno-icone.svg -o /tmp/syno-icones
cp /tmp/syno-icones/{32x32.png,128x128.png,128x128@2x.png,icon.png,icon.icns,icon.ico} src-tauri/icons/
npx tauri icon ../marca/syno-bandeja.svg -o /tmp/syno-bandeja -p 64
cp /tmp/syno-bandeja/64x64.png src-tauri/icons/tray.png
```

No Android, o mesmo desenho está em `ic_launcher_foreground.xml` e `ic_syno.xml`.
