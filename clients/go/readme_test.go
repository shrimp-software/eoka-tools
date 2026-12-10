package eoka

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

var declares = map[string]*regexp.Regexp{
	"ctx":               regexp.MustCompile(`(?m)^\s*ctx\s*:=`),
	"b":                 regexp.MustCompile(`(?m)^\s*b, err\s*:=`),
	"page":              regexp.MustCompile(`(?m)^\s*page(, err)?\s*:=`),
	"err":               regexp.MustCompile(`(?m)^\s*(_|[a-z]+), err\s*:=`),
	"browserWSEndpoint": regexp.MustCompile(`browserWSEndpoint\s*:=`),
}

var parameters = map[string]string{
	"ctx":               "context.Context",
	"b":                 "*eoka.Browser",
	"page":              "*eoka.Page",
	"err":               "error",
	"browserWSEndpoint": "string",
}

func TestReadmeGoSnippetsCompile(t *testing.T) {
	if testing.Short() {
		t.Skip("builds a module")
	}
	gobin, err := exec.LookPath("go")
	if err != nil {
		t.Skip("go tool not found")
	}
	readme, err := os.ReadFile("README.md")
	if err != nil {
		t.Fatal(err)
	}
	blocks := regexp.MustCompile("(?s)```go\n(.*?)```").FindAllStringSubmatch(string(readme), -1)
	var source strings.Builder
	source.WriteString("package readme\n\nimport (\n\t\"context\"\n\t\"errors\"\n\t\"fmt\"\n\t\"log\"\n\t\"time\"\n\n\teoka \"github.com/shrimp-software/eoka-tools/clients/go\"\n\t\"github.com/shrimp-software/eoka-tools/clients/go/ops\"\n)\n\n")
	source.WriteString("var _, _, _, _, _ = context.Background, errors.Is, fmt.Println, log.Fatal, time.Second\nvar _ = ops.New\n\n")
	compiled := 0
	for index, block := range blocks {
		body := block[1]
		if strings.HasPrefix(strings.TrimSpace(body), "import ") {
			continue
		}
		var params []string
		var uses []string
		for _, name := range []string{"ctx", "b", "page", "err", "browserWSEndpoint"} {
			if declares[name].MatchString(body) || (name == "err" && !strings.Contains(body, "err")) {
				continue
			}
			if !regexp.MustCompile(`\b` + name + `\b`).MatchString(body) {
				continue
			}
			params = append(params, name+" "+parameters[name])
			uses = append(uses, name)
		}
		fmt.Fprintf(&source, "func block%d(%s) {\n", index+1, strings.Join(params, ", "))
		for _, name := range uses {
			fmt.Fprintf(&source, "\t_ = %s\n", name)
		}
		source.WriteString(body)
		source.WriteString("}\n\n")
		compiled++
	}
	if compiled < 5 {
		t.Fatalf("found only %d Go snippets in README.md", compiled)
	}
	root, err := filepath.Abs(".")
	if err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	mod := "module readme\n\ngo 1.24\n\nrequire github.com/shrimp-software/eoka-tools/clients/go v0.0.0\n\nreplace github.com/shrimp-software/eoka-tools/clients/go => " + root + "\n"
	if err := os.WriteFile(filepath.Join(dir, "go.mod"), []byte(mod), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "readme.go"), []byte(source.String()), 0o600); err != nil {
		t.Fatal(err)
	}
	build := exec.Command(gobin, "vet", "./...")
	build.Dir = dir
	build.Env = append(os.Environ(), "GOFLAGS=-mod=mod", "GOPROXY=off", "GOWORK=off")
	if out, err := build.CombinedOutput(); err != nil {
		t.Fatalf("README Go snippets do not compile:\n%s\n%s", out, source.String())
	}
}
