//go:build !jiradev

package jira

// jiraDevHook no hace nada en el binario normal. La versión de desarrollo (jira_dev.go, etiqueta jiradev) existe solo
// para probar contra un Jira falso y nunca se compila en lo que se instala.
func jiraDevHook(j *Service) {}
