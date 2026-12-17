# KeyLocker

Overlay para Windows, escrito em Rust, que mostra por cima do jogo as teclas e
os movimentos do controle. Não precisa de OBS.

## Feito para ser leve

- Janelas nativas do Windows e desenho por CPU: não usa a placa de vídeo do jogo
  para desenhar.
- Só redesenha quando algo muda.
- Escolha entre 60 ou 30 atualizações por segundo.
- Um único `.exe`, sem instalar nada.

## Recursos

- Detecção automática do controle (Xbox, PlayStation, Switch e compatíveis),
  inclusive se for conectado depois.
- Analógicos, gatilhos com intensidade, direcional e botões.
- Teclado ABNT2 e mouse: escolha as teclas, use um modelo (WASD, FPS, MOBA,
  Setas) ou **Detectar teclas**.
- Painéis em qualquer posição, de 40% a 400%, com opacidade e cor ajustáveis.
- Modo automático: mostra só o que está em uso.
- O clique atravessa o overlay e ele não tira o foco do jogo.

| Atalho | Ação |
|---|---|
| Ctrl+Shift+F9 | mostrar / ocultar |
| Ctrl+Shift+F10 | mover (arrastar) e redimensionar (roda do mouse) |

## Compilar

Instale o [Rust](https://rustup.rs), o *Visual Studio Build Tools* (C++) e o
CMake. O SDL2 (leitura do controle) é compilado junto.

```
cargo run --release
```

Se o CMake 4 reclamar do SDL2, defina `CMAKE_POLICY_VERSION_MINIMUM=3.5`.

No GitHub, a aba **Actions** gera o `.exe` (artefato `KeyLocker-windows`).

## Limitações

- Use o jogo em **janela sem bordas**; em tela cheia exclusiva o overlay pode não
  aparecer.
- Se o jogo roda como administrador, rode o KeyLocker como administrador.
- Para gravar o overlay, capture a **tela**, não só a janela do jogo.
- Controles que o SDL não reconhece não são exibidos.
- Alguns anticheats restringem overlays. Confira as regras do jogo.

## Privacidade

Consulta apenas o estado atual das teclas. Não grava o que é digitado e não usa
a internet. As preferências ficam em `%APPDATA%\KeyLocker\config.ini`.

## Testes

```
cargo test
```
