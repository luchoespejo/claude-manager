package com.luchoespejo.claude_manager_v3

import android.view.View
import android.view.ViewGroup
import io.flutter.embedding.android.FlutterFragmentActivity
import io.flutter.embedding.android.FlutterView

// local_auth (la huella) exige una FragmentActivity.
class MainActivity : FlutterFragmentActivity() {
    // Teclado fantasma: al volver de otra app, la pantalla quedaba achicada con una franja vacía donde estaba el teclado.
    // Causa (motor de Flutter, ImeSyncDeferringInsetsCallback): al empezar la animación del teclado marca «animando» y,
    // mientras dure, descarta todos los márgenes (insets) que manda Android; recién lo desmarca cuando la animación
    // termina. Si la app pasa a segundo plano a mitad de la animación, ese final no llega y Flutter queda sordo con la
    // última altura del teclado. Pedir los márgenes de nuevo no sirve: los descarta el mismo filtro.
    // Al recuperar el foco se le pasan a la FlutterView los márgenes reales directo, salteando ese filtro (lo mismo que
    // hace el motor durante la animación). El filtro se destraba solo la próxima vez que el teclado se anime completo.
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus) return
        val vista = buscarFlutterView(window.decorView) ?: return
        val margenes = vista.rootWindowInsets ?: return
        vista.onApplyWindowInsets(margenes)
    }

    private fun buscarFlutterView(v: View): FlutterView? {
        if (v is FlutterView) return v
        if (v is ViewGroup) {
            for (i in 0 until v.childCount) buscarFlutterView(v.getChildAt(i))?.let { return it }
        }
        return null
    }
}
