// Package web lleva la interfaz de la PC (HTML y JS sueltos) embebida en el binario.
package web

import "embed"

// FS contiene la carpeta static/. go:embed no puede salir de la carpeta del paquete, por eso vive acá.
//
//go:embed static
var FS embed.FS
