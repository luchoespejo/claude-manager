package orch

import "encoding/json"

// RPC atiende un pedido JSON-RPC del servidor MCP que claude usa para hablar con el orquestador (worker=false) o con un
// worker (worker=true). Devuelve la respuesta lista para mandar, o nil si era una notificación, que no lleva respuesta.
// El protocolo vive acá y no en el handler HTTP: el handler solo lee el cuerpo y escribe lo que devuelve esto.
func (m *Service) RPC(worker bool, id string, req RPCReq) map[string]any {
	if len(req.ID) == 0 {
		return nil
	}
	reply := func(result any) map[string]any {
		return map[string]any{"jsonrpc": "2.0", "id": req.ID, "result": result}
	}
	switch req.Method {
	case "initialize":
		var p struct {
			ProtocolVersion string `json:"protocolVersion"`
		}
		json.Unmarshal(req.Params, &p)
		if p.ProtocolVersion == "" {
			p.ProtocolVersion = "2025-03-26"
		}
		return reply(map[string]any{"protocolVersion": p.ProtocolVersion, "capabilities": map[string]any{"tools": map[string]any{}},
			"serverInfo": map[string]any{"name": "cpm", "version": "1"}})
	case "ping":
		return reply(map[string]any{})
	case "tools/list":
		if worker {
			return reply(map[string]any{"tools": workerTools})
		}
		return reply(map[string]any{"tools": orchTools})
	case "tools/call":
		var p struct {
			Name string         `json:"name"`
			Args map[string]any `json:"arguments"`
		}
		json.Unmarshal(req.Params, &p)
		var text string
		var isErr bool
		if worker {
			if p.Name != "approve" {
				text, isErr = "herramienta desconocida", true
			} else {
				b, _ := json.Marshal(m.approve(id, p.Args))
				text = string(b)
			}
		} else {
			text, isErr = m.callTool(id, p.Name, p.Args)
		}
		return reply(map[string]any{"content": []any{map[string]any{"type": "text", "text": clip(text, maxReply)}}, "isError": isErr})
	}
	return map[string]any{"jsonrpc": "2.0", "id": req.ID, "error": map[string]any{"code": -32601, "message": "método desconocido"}}
}
