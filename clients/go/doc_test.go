package eoka

import (
	"go/ast"
	"go/parser"
	"go/token"
	"io/fs"
	"strings"
	"testing"
)

func TestExportedIdentifiersHaveDocComments(t *testing.T) {
	fset := token.NewFileSet()
	notTest := func(info fs.FileInfo) bool { return !strings.HasSuffix(info.Name(), "_test.go") }
	pkgs := map[string]*ast.Package{}
	for _, dir := range []string{".", "ops"} {
		parsed, err := parser.ParseDir(fset, dir, notTest, parser.ParseComments)
		if err != nil {
			t.Fatal(err)
		}
		for name, pkg := range parsed {
			pkgs[dir+"/"+name] = pkg
		}
	}
	missing := func(pos token.Pos, name string) {
		t.Errorf("%s: exported %s has no doc comment", fset.Position(pos), name)
	}
	for _, pkg := range pkgs {
		for _, file := range pkg.Files {
			for _, decl := range file.Decls {
				switch decl := decl.(type) {
				case *ast.FuncDecl:
					if decl.Name.IsExported() && decl.Doc == nil && exportedReceiver(decl) {
						missing(decl.Pos(), decl.Name.Name)
					}
				case *ast.GenDecl:
					for _, spec := range decl.Specs {
						switch spec := spec.(type) {
						case *ast.TypeSpec:
							if spec.Name.IsExported() && spec.Doc == nil && decl.Doc == nil {
								missing(spec.Pos(), spec.Name.Name)
							}
							if spec.Name.IsExported() {
								undocumentedMembers(spec, missing)
							}
						case *ast.ValueSpec:
							grouped := decl.Lparen.IsValid()
							for _, name := range spec.Names {
								if name.IsExported() && spec.Doc == nil && spec.Comment == nil && (decl.Doc == nil || grouped) {
									missing(name.Pos(), name.Name)
								}
							}
						}
					}
				}
			}
		}
	}
}

func exportedReceiver(decl *ast.FuncDecl) bool {
	if decl.Recv == nil {
		return true
	}
	receiver := decl.Recv.List[0].Type
	if star, ok := receiver.(*ast.StarExpr); ok {
		receiver = star.X
	}
	ident, ok := receiver.(*ast.Ident)
	return !ok || ident.IsExported()
}

func undocumentedMembers(spec *ast.TypeSpec, missing func(token.Pos, string)) {
	var fields *ast.FieldList
	switch typ := spec.Type.(type) {
	case *ast.StructType:
		fields = typ.Fields
	case *ast.InterfaceType:
		fields = typ.Methods
	default:
		return
	}
	for _, field := range fields.List {
		if field.Doc != nil || field.Comment != nil {
			continue
		}
		for _, name := range field.Names {
			if name.IsExported() {
				missing(name.Pos(), spec.Name.Name+"."+name.Name)
			}
		}
	}
}
