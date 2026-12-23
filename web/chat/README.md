# Isla del chat

La vista de conversación del modo chat (como el de Orca). Es React, portada del IDE; el resto del manager sigue en JS plano y
la carga recién al abrir el primer chat (`internal/web/static/js/sesion/chat.js`).

El resultado compilado (`internal/web/static/chat/chat.js` y `chat.css`) **se versiona**: el manager se actualiza con
`git pull` + `go build`, sin node. Después de tocar algo acá hay que recompilar y commitear también lo compilado:

```
cd web/chat
npm install
npm test
npm run build
```

El servidor está en `internal/app/chat_http.go` y `internal/chat`.
