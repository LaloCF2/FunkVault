package com.lalocf.funkvault

import androidx.core.content.FileProvider

/** Proveedor propio para compartir/instalar archivos (evita choques con otros FileProvider). */
class FvFileProvider : FileProvider()
