<p align="center">
  <img src="assets/icon.png" width="72" height="72" alt="Icono de IDPhoto">
</p>
<h1 align="center">IDPhoto</h1>
<p align="center">Editor de retratos para Windows con encuadre automático y exportación por lotes.</p>
<p align="center">
  <strong><a href="https://github.com/IncogNito-xyz/IDPhoto/releases/latest/download/IDPhoto-Windows-x64.zip">Descargar para Windows x64</a></strong>
  &nbsp; · &nbsp; <a href="https://github.com/IncogNito-xyz/IDPhoto/archive/refs/tags/v1.0.0.zip">Código fuente 1.0.0</a>
  &nbsp; · &nbsp; <a href="https://github.com/IncogNito-xyz/IDPhoto/releases">Versiones</a>
</p>

![IDPhoto en modo oscuro con el rostro centrado, las guías del recorte y la vista previa de un JPG de 111 × 96 px](capturas/editor.png)

IDPhoto detecta rostros y propone un encuadre para cada imagen. Elige las medidas una vez para todo el lote, revisa cada foto y ajusta su posición antes de exportar. El recorte conserva las proporciones del rostro y el procesamiento se realiza en tu equipo.

## Empezar en Windows

1. Descarga **[IDPhoto-Windows-x64.zip](https://github.com/IncogNito-xyz/IDPhoto/releases/latest/download/IDPhoto-Windows-x64.zip)** y extrae el contenido en una carpeta.
2. Abre **IDPhoto.exe**. La versión portátil incluye el detector de rostros y el codificador JPEG.
3. Arrastra una o varias imágenes o selecciona **Importar fotos**. Puedes usar JPG, JPEG, PNG, WebP, BMP y TIFF.
4. Indica el **ancho** y el **alto** en píxeles. El valor inicial es **111 × 96 px**. Puedes invertir las medidas o elegir un preajuste.
5. Revisa las miniaturas. Arrastra la foto para moverla, usa la rueda para acercar o alejar y gira la imagen en pasos de 90°. Si hay más de un rostro, el contador permite seleccionar otro. El aviso naranja señala las fotos que necesitan encuadre manual.
6. Elige **JPG** o **JPEG**, ajusta la calidad y comprueba el peso de salida en la vista previa. Pulsa **Exportar** para guardar el lote. La flecha junto al botón permite exportar solo la foto activa.

Elige una carpeta de destino existente. Si el nombre ya está ocupado, IDPhoto añade un número al archivo y conserva el original.

**Requisitos** · Windows de 64 bits (x64), [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) y [Microsoft Visual C++ Redistributable x64](https://aka.ms/vs/17/release/vc_redist.x64.exe). Para utilizar la aplicación basta con la versión portátil. El código fuente se ofrece por separado.

## Capturas

| Importación de fotografías | Tema claro y recorte vertical |
| --- | --- |
| [![Inicio con la zona para arrastrar fotos](capturas/inicio.png)](capturas/inicio.png) | [![Retrato de 354 × 472 px en el tema claro](capturas/claro.png)](capturas/claro.png) |

<details>
<summary>Ver los créditos y enlaces de la aplicación en ambos temas</summary>

| Tema oscuro | Tema claro |
| --- | --- |
| ![Créditos en tema oscuro](capturas/creditos.png) | ![Créditos en tema claro](capturas/creditos-claro.png) |

</details>

## Atajos

| Acción | Teclas |
| --- | --- |
| Importar fotos | Ctrl + O |
| Cambiar de foto | ← / → |
| Ajustar el zoom | + / − |
| Alternar original y recorte | Espacio |
| Mostrar u ocultar guías | G |
| Deshacer o rehacer | Ctrl + Z / Ctrl + Y |
| Exportar el lote | Ctrl + E |
| Exportar la foto activa | Ctrl + Mayús + E |
| Quitar una foto del lote | Supr |

## Calidad y privacidad

- La vista previa muestra el peso del JPEG codificado. JPG y JPEG cambian la extensión del archivo. Ambos usan MozJPEG con una calidad inicial del 85 %. La compresión JPEG tiene pérdida.
- El recorte usa una escala uniforme y remuestreo Lanczos3. Ampliar una imagen pequeña puede reducir la nitidez. La aplicación respeta la orientación EXIF y coloca las transparencias sobre un fondo blanco.
- El detector localiza caras en la imagen. Revisa los perfiles, las fotos oscuras y los rostros parcialmente cubiertos. Los ajustes manuales de cada foto se conservan durante la sesión.
- Las fotografías se procesan localmente. Las preferencias se guardan en `%LOCALAPPDATA%\IDPhoto\ajustes.json`. Al cerrar se descartan la lista y los encuadres. Conserva los originales en su ubicación hasta terminar la exportación.
- La entrada admite hasta 100 megapíxeles. La salida admite hasta 8192 px por lado y 32 megapíxeles en total. La memoria y el decodificador también pueden limitar el tamaño efectivo.

## Compilar desde el código fuente

En Windows x64 instala [Rust estable con MSVC](https://rustup.rs/), [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) con la carga de trabajo de C++ para escritorio y Windows SDK, y [NASM](https://www.nasm.us/) en el PATH. La primera compilación descarga las dependencias fijadas en `Cargo.lock`.

Desde la carpeta que contiene `Cargo.toml`, ejecuta en PowerShell los siguientes comandos.

```powershell
cargo test --release --locked
cargo build --release --locked
```

Cargo genera `target\release\idphoto.exe`. Para ejecutar las pruebas, compilar y preparar el ZIP de Windows en un solo paso, usa `.\Compilar.ps1`. Los archivos de distribución quedan en `target\distribucion` con la configuración predeterminada.

La prueba opcional del detector utiliza una fotografía frontal local en `qa\portrait.jpg` y genera `qa\crop.jpg`. Puedes ejecutarla con `cargo test --release --locked portrait -- --ignored`. La carpeta `qa` está excluida de Git.

## Autor y créditos

Desarrollado por **Julio Pasquier** · [www.codexni.com](https://www.codexni.com/) · [Licencia MIT](LICENSE)

| Componente | Proyectos |
| --- | --- |
| Detección de rostros | [SeetaFace](https://github.com/seetaface/SeetaFaceEngine) · [RustFace](https://github.com/atomashpolskiy/rustface) |
| Imágenes | [image](https://github.com/image-rs/image) · [fast_image_resize](https://github.com/cykooz/fast_image_resize) |
| Compresión | [MozJPEG](https://github.com/mozilla/mozjpeg) · [mozjpeg-rust](https://github.com/ImageOptim/mozjpeg-rust) · [mozjpeg-sys](https://github.com/kornelski/mozjpeg-sys) |
| Interfaz | [Tao](https://github.com/tauri-apps/tao) · [Wry](https://github.com/tauri-apps/wry) · [WebView2-rs](https://github.com/wravery/webview2-rs) · [RFD](https://github.com/PolyMeilex/rfd) · [Lucide](https://github.com/lucide-icons/lucide) |
| Datos | [Serde](https://github.com/serde-rs/serde) · [serde_json](https://github.com/serde-rs/json) · [Base64](https://github.com/marshallpierce/rust-base64) |
| Desarrollo | [Rust](https://github.com/rust-lang/rust) · [anyhow](https://github.com/dtolnay/anyhow) · [winresource](https://github.com/BenjaminRi/winresource) · [windows-rs](https://github.com/microsoft/windows-rs) |

Los componentes de terceros conservan sus [licencias y avisos originales](LICENCIAS.txt). Las capturas del editor usan el [retrato oficial de Barack Obama, fotografía de Pete Souza para la Casa Blanca](https://commons.wikimedia.org/wiki/File:President_Barack_Obama.jpg), como ejemplo de encuadre.

This software is based in part on the work of the Independent JPEG Group.
