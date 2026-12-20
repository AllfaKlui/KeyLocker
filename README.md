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

Na aba **Teclas**, escolha o modelo: ABNT2, US completo ou US 75% (como o Ajazz
AK820). A leitura segue a posição física da tecla, em qualquer idioma do
Windows. A tecla Fn e o botão giratório não são mostrados.

| Atalho | Ação |
|---|---|
| Ctrl+Shift+F9 | mostrar / ocultar |
| Ctrl+Shift+F10 | mover (arrastar) e redimensionar (roda do mouse) |

## Replay do Brawlhalla

Na aba **Replay**, arraste um arquivo `.replay` (ficam em
`%USERPROFILE%\BrawlhallaReplays`) ou clique na área para escolher.

1. Clique em **Sou eu** no seu nome. O KeyLocker lembra nos próximos replays.
2. Você aparece como painel principal e os outros como 2º, 3º e 4º.
3. Abra o mesmo replay no jogo e aperte **Ctrl+Shift+F7** quando ele começar.
   Ajuste com Ctrl+Shift+← e →.

Cada jogador tem o botão **Usa:** que alterna entre **Ações** (pular, ataque leve,
esquiva...), **Teclado** e **Controle**. A escolha é lembrada por conta do jogo.
O replay guarda ações, não teclas físicas; por isso a aba **Comandos** deixa você
dizer quais teclas e botões usa (clique no campo e aperte a tecla ou botão; Esc
cancela). Os padrões são só uma suposição. Atualizações do jogo podem mudar o
formato do arquivo.

Formato do arquivo documentado por
[BrawlhallaReplayLibrary](https://github.com/allhailcheese/BrawlhallaReplayLibrary) (MIT).

## Vídeo com as teclas (.mp4)

O arquivo `.replay` não tem imagem, só comandos. Por isso o vídeo vem de uma
gravação sua do replay rodando no jogo (Xbox Game Bar: Win+Alt+R, ShadowPlay, OBS...).

1. Instale o ffmpeg uma vez: abra o Terminal do Windows e rode `winget install ffmpeg`
   (depois feche e abra o KeyLocker). Ou coloque `ffmpeg.exe` e `ffprobe.exe` ao lado
   do `KeyLocker.exe`.
2. Na aba **Replay**, carregue o `.replay` e escolha quem é você e o aparelho de cada um.
3. Na aba **Vídeo**, clique em **Escolher vídeo gravado** (ou arraste o arquivo).
4. Ache no vídeo o instante em que a partida começa e clique em **Marcar aqui**.
   Use o ajuste fino do atraso até as teclas acenderem junto com os golpes.
5. Escolha o canto das teclas e clique em **Exportar .mp4**. O arquivo novo fica ao lado
   do original (`nome_teclas.mp4`) e o original não é alterado.

O tamanho das teclas no vídeo segue o "Tamanho" de cada jogador na aba Replay.

## Visual

Na aba **Visual**: teclas soltas ou em formato de teclado, só botões ou desenho
do controle, efeito 3D e coluna de botões extras (L4, R4, L5, R5) à esquerda ou
à direita. Os extras só acendem em controles que os informam separadamente (como
Xbox Elite e DualSense Edge); nos demais, o botão traseiro costuma repetir outro.

## Gravar e rever no replay

O KeyLocker grava os seus movimentos e os mostra de novo enquanto você assiste
ao replay do jogo.

1. Quando a partida começar, aperte **Ctrl+Shift+F8**. Aperte de novo no fim.
2. Abra o replay no jogo, deixe no começo e aperte **Ctrl+Shift+F7** junto com o
   início dele.
3. Ajuste a sincronia se precisar.

| Atalho | Ação |
|---|---|
| Ctrl+Shift+F8 | gravar / parar |
| Ctrl+Shift+F7 | reproduzir a última / parar |
| Ctrl+Shift+F6 | pausar / continuar |
| Ctrl+Shift+← e → | voltar / avançar 0,5 s |
| Ctrl+Shift+↓ e ↑ | velocidade (0,25x a 2x) |

A sincronia é manual: o KeyLocker não lê o arquivo de replay do jogo. Só dá para
rever partidas gravadas pelo KeyLocker.

## Compilar

Instale o [Rust](https://rustup.rs), o *Visual Studio Build Tools* (C++) e o
CMake. O SDL2 (leitura do controle) é compilado junto.

```
cargo run --release
```

Se o CMake 4 reclamar do SDL2, defina `CMAKE_POLICY_VERSION_MINIMUM=3.5`.

No GitHub, a aba **Actions** gera o `.exe` (artefato `KeyLocker-windows`).

## Atualização automática

O KeyLocker procura sozinho, ao abrir, uma versão nova na aba **Releases** do
repositório (aba **Atualização**, onde também dá para verificar na hora). Se
houver, um clique baixa, troca o programa e reabre. As configurações são mantidas.

Para publicar uma versão nova:

1. Envie o código alterado ao GitHub.
2. Em **Releases > Draft a new release**, crie a tag (por exemplo `v0.6.1`) e
   clique em **Publish release**.
3. Em cerca de 3 minutos o GitHub compila e anexa o `.exe` à release. Quem
   estiver com o programa aberto recebe o aviso na próxima abertura.

A versão do programa é tirada da tag, então não precisa editar o `Cargo.toml`.
O programa só baixa arquivos publicados em `github.com/AllfaKlui/KeyLocker/releases`.
Se o repositório for privado, a atualização automática não funciona.

## Limitações

- Use o jogo em **janela sem bordas**; em tela cheia exclusiva o overlay pode não
  aparecer.
- Se o jogo roda como administrador, rode o KeyLocker como administrador.
- Para gravar o overlay, capture a **tela**, não só a janela do jogo.
- Controles que o SDL não reconhece não são exibidos.
- Alguns anticheats restringem overlays. Confira as regras do jogo.

## Privacidade

Não usa a internet. Só grava quando você pede, e apenas as teclas escolhidas para
aparecer na tela, além do controle. Um aviso fica visível durante a gravação. Os
arquivos ficam em `%APPDATA%\KeyLocker\gravacoes` e as preferências em
`%APPDATA%\KeyLocker\config.ini`.

## Testes

```
cargo test
```
