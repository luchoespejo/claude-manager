package jira

import (
	"context"
	"os"
	"strings"
)

// Operaciones sobre las cuentas: alta, cambio, baja y prueba de conexión. Son los casos de uso que los handlers HTTP
// llaman; la validación y el guardado viven acá, no en el handler.

// Accounts lista las cuentas con un indicador de si tienen token, sin mostrar el token.
func (j *Service) Accounts() []AccountView {
	j.mu.Lock()
	defer j.mu.Unlock()
	out := make([]AccountView, 0, len(j.accounts))
	for _, ac := range j.accounts {
		out = append(out, AccountView{ac, j.readToken(ac.ID) != ""})
	}
	return out
}

// CreateAccount da de alta una cuenta. Los datos inválidos vuelven como *InputError.
func (j *Service) CreateAccount(b Body) (AccountView, error) {
	name, color, email, err := CleanFields(b.Name, b.Color, b.Email)
	var site, token string
	if err == nil {
		site, err = j.cleanSite(b.Site)
	}
	if err == nil {
		tk := ""
		if b.Token != nil {
			tk = *b.Token
		}
		token, err = CleanToken(tk)
	}
	if err != nil {
		return AccountView{}, &InputError{err}
	}
	j.mu.Lock()
	defer j.mu.Unlock()
	if len(j.accounts) >= 10 {
		return AccountView{}, inputErr("hay demasiadas cuentas de Jira")
	}
	alerts := Alerts{Assigned: true, Status: true}
	if b.Alerts != nil {
		alerts = *b.Alerts
	}
	ac := Account{ID: newID(), Name: name, Color: color, Site: site, Email: email, Alerts: alerts}
	if b.Hidden != nil {
		hid, err := CleanHidden(*b.Hidden)
		if err != nil {
			return AccountView{}, &InputError{err}
		}
		ac.Hidden = hid
	}
	if b.Workspaces != nil {
		ws, err := CleanWorkspaces(*b.Workspaces)
		if err != nil {
			return AccountView{}, &InputError{err}
		}
		ac.Workspaces = ws
	}
	if err := j.writeToken(ac.ID, token); err != nil {
		return AccountView{}, errNoSaveToken
	}
	j.accounts = append(j.accounts, ac)
	if err := j.saveLocked(); err != nil {
		return AccountView{}, err
	}
	return AccountView{ac, true}, nil
}

// UpdateAccount cambia una cuenta. Los campos que no vienen se conservan: así se puede cambiar solo el color o solo el token.
func (j *Service) UpdateAccount(id string, b Body) (AccountView, error) {
	j.mu.Lock()
	defer j.mu.Unlock()
	cur, ok := j.find(id)
	if !ok {
		return AccountView{}, ErrNotFound
	}
	if b.Name == "" {
		b.Name = cur.Name
	}
	if b.Color == "" {
		b.Color = cur.Color
	}
	if b.Email == "" {
		b.Email = cur.Email
	}
	if b.Site == "" {
		b.Site = cur.Site
	}
	name, color, email, err := CleanFields(b.Name, b.Color, b.Email)
	var site, token string
	if err == nil {
		site, err = j.cleanSite(b.Site)
	}
	if err == nil && b.Token != nil {
		token, err = CleanToken(*b.Token)
	}
	if err != nil {
		return AccountView{}, &InputError{err}
	}
	if b.Token != nil {
		if err := j.writeToken(id, token); err != nil {
			return AccountView{}, errNoSaveToken
		}
	}
	upd := Account{ID: id, Name: name, Color: color, Site: site, Email: email, Alerts: cur.Alerts}
	if b.Alerts != nil {
		upd.Alerts = *b.Alerts
	}
	upd.Hidden = cur.Hidden
	if b.Hidden != nil {
		hid, err := CleanHidden(*b.Hidden)
		if err != nil {
			return AccountView{}, &InputError{err}
		}
		upd.Hidden = hid
		if strings.Join(hid, ",") != strings.Join(cur.Hidden, ",") {
			// Cambia qué tarjetas se ven: sin esto, las que dejan de verse saldrían como «te la sacaron».
			delete(j.snap, id)
			j.saveSnapLocked()
		}
	}
	upd.Workspaces = cur.Workspaces
	if b.Workspaces != nil {
		ws, err := CleanWorkspaces(*b.Workspaces)
		if err != nil {
			return AccountView{}, &InputError{err}
		}
		upd.Workspaces = ws
	}
	for i := range j.accounts {
		if j.accounts[i].ID == id {
			j.accounts[i] = upd
		}
	}
	delete(j.cache, id) // el sitio, el correo o el token pudieron cambiar
	if err := j.saveLocked(); err != nil {
		return AccountView{}, err
	}
	return AccountView{upd, j.readToken(id) != ""}, nil
}

// DeleteAccount borra la cuenta, su token y todo lo que se recordaba de ella.
func (j *Service) DeleteAccount(id string) error {
	j.mu.Lock()
	defer j.mu.Unlock()
	if _, ok := j.find(id); !ok {
		return ErrNotFound
	}
	keep := j.accounts[:0]
	for _, ac := range j.accounts {
		if ac.ID != id {
			keep = append(keep, ac)
		}
	}
	j.accounts = keep
	delete(j.cache, id)
	delete(j.snap, id)
	j.saveSnapLocked()
	os.Remove(j.tokenPath(id))
	return j.saveLocked()
}

// TestConnection prueba la conexión. Con id usa la cuenta guardada (y su token); sin él, los datos que vengan en el cuerpo,
// para probar antes de guardar. Los problemas de datos van dentro del Check, no como error: solo ErrNotFound es error.
func (j *Service) TestConnection(ctx context.Context, id string, b Body) (Check, error) {
	site, email, token := b.Site, strings.TrimSpace(b.Email), ""
	if id != "" {
		j.mu.Lock()
		cur, ok := j.find(id)
		tk := j.readToken(id)
		j.mu.Unlock()
		if !ok {
			return Check{}, ErrNotFound
		}
		site, email, token = cur.Site, cur.Email, tk
		if b.Token != nil && strings.TrimSpace(*b.Token) != "" { // probar un token nuevo antes de reemplazarlo
			token = strings.TrimSpace(*b.Token)
		}
	} else if b.Token != nil {
		token = strings.TrimSpace(*b.Token)
	}
	site, err := j.cleanSite(site)
	if err != nil {
		return Check{Error: err.Error()}, nil
	}
	if token == "" || email == "" {
		return Check{Error: "faltan el correo o el token"}, nil
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	return j.check(ctx, site, email, token), nil
}

// ProbeConnection es el paso 1 del alta: prueba la conexión y, si anda, trae los proyectos para elegir. No guarda nada.
func (j *Service) ProbeConnection(ctx context.Context, b Body) Probe {
	site, err := j.cleanSite(b.Site)
	if err != nil {
		return Probe{Check: Check{Error: err.Error()}}
	}
	email, token := strings.TrimSpace(b.Email), ""
	if b.Token != nil {
		token = strings.TrimSpace(*b.Token)
	}
	if token == "" || email == "" {
		return Probe{Check: Check{Error: "faltan el correo o el token"}}
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	c := j.check(ctx, site, email, token)
	out := Probe{Check: c, List: []Project{}}
	if c.OK {
		if list, err := j.projectList(ctx, site, email, token, nil); err == nil {
			out.List = list
		}
	}
	return out
}
