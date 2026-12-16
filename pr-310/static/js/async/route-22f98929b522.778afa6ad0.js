"use strict";(self.rspackChunkimferno_docs=self.rspackChunkimferno_docs||[]).push([[27],{PC(e,t,s){s.N(t),s.d(t,{default:()=>d});var r=s.r("X"),n=s.r("l4"),a=s.r("Xh"),i=JSON.parse('{"doc":"ST 334-1","editions":"2007, 2015","fullTitle":"Vertical Ancillary Data Mapping of Caption Data and Other Related Data","note":"As ST 2067-2 §5.6 requires it for CDP Track Files, reported under ST 2067-2. ST 2067-2:2016 cites the 2007 edition, :2020 the 2015 edition. Checked: every ANC packet of a CDP Track File has DID 61h and SDID 01h, the closed captioning (CEA-708) payload of Table 1. Not checked: the CDP inside the packets (§5.3.1).","requirementList":false,"rules":null,"status":"Partial","title":"ST 334-1 Caption Data in VANC"}');function o(e){let t={a:"a",h1:"h1",...n.R(),...e.components};return(0,r.jsxs)(r.Fragment,{children:[`
`,`
`,(0,r.jsxs)(t.h1,{id:"st-334-1-caption-data-in-vanc",children:[(0,r.jsx)(t.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#st-334-1-caption-data-in-vanc",children:"#"}),"ST 334-1 Caption Data in VANC"]}),`
`,(0,r.jsx)(a.A,{data:i})]})}function d(){let e=arguments.length>0&&void 0!==arguments[0]?arguments[0]:{},{wrapper:t}={...n.R(),...e.components};return t?(0,r.jsx)(t,{...e,children:(0,r.jsx)(o,{...e})}):o(e)}d.__RSPRESS_PAGE_META={},d.__RSPRESS_PAGE_META["reference%2Frequirements%2Fst334-1.mdx"]={toc:[],title:"ST 334-1 Caption Data in VANC",headingTitle:"ST 334-1 Caption Data in VANC",frontmatter:{title:"ST 334-1 Caption Data in VANC",description:"What imferno checks of ST 334-1.",pageType:"doc-wide",outline:!1}}},Xh(e,t,s){s.d(t,{A:()=>h});var r=s.r("X"),n=s.r("l4"),a=s.r("GB");function i(e){let t={p:"p",...n.R(),...e.components};return(0,r.jsxs)(r.Fragment,{children:[`
`,`
`,(0,r.jsx)(a.D,{level:2,id:e.s.edition,children:e.s.edition}),`
`,(0,r.jsxs)(t.p,{children:["Shall and shall not: ",e.s.shall.covered," of ",e.s.shall.checkable," checkable requirements covered (",e.s.shall.byRules," by rules, ",e.s.shall.bySchema," by the schema), ",e.s.shall.notCovered," not covered, ",e.s.shall.nmc,` not machine-checkable.
Should and should not: `,e.s.should.covered," of ",e.s.should.checkable," checkable covered, ",e.s.should.notCovered," not covered, ",e.s.should.nmc,` not machine-checkable.
Tests: `,e.s.tests.tested," of ",e.s.tests.checked," requirements checked by rules have a test that asserts each of their rules fires; in ",e.s.tests.explicit," of them the tests name this edition.",(0,r.jsx)(a.y,{document:e.s.document})]}),`
`,(0,r.jsx)(a.U,{rows:e.s.rows}),`
`,(0,r.jsx)(a.j,{cond:1===e.s.notListed,children:(0,r.jsx)("p",{className:"req-not-listed",children:"Not listed: 1 sentence that defines a term or a value, or that is a requirement on software, processes or other specifications. It is not counted."})}),`
`,(0,r.jsx)(a.j,{cond:e.s.notListed>1,children:(0,r.jsxs)("p",{className:"req-not-listed",children:["Not listed: ",e.s.notListed," sentences that define a term or a value, or that are requirements on software, processes or other specifications. They are not counted."]})})]})}function o(){let e=arguments.length>0&&void 0!==arguments[0]?arguments[0]:{},{wrapper:t}={...n.R(),...e.components};return t?(0,r.jsx)(t,{...e,children:(0,r.jsx)(i,{...e})}):i(e)}function d(e){let t={a:"a",code:"code",h2:"h2",p:"p",strong:"strong",...n.R(),...e.components};return(0,r.jsxs)(r.Fragment,{children:[`
`,`
`,(0,r.jsxs)(t.p,{children:[e.data.fullTitle,"."]}),`
`,(0,r.jsxs)(a.j,{cond:e.data.requirementList,children:[(0,r.jsx)(a.v,{coverage:e.data.coverage}),(0,r.jsx)(a.E,{as:"p",html:e.data.note}),(0,r.jsxs)(t.p,{children:["Below, every requirement of each edition of ",e.data.doc,`, counted as described under
`,(0,r.jsx)(t.a,{href:"/reference/standards.html#requirement-coverage",children:"Requirement coverage"}),`, and how
imferno covers it. The descriptions are imferno's own short summaries;
the standard is the authority. The Tests line under the rules counts the tests that
assert the requirement's rules fire, naming that edition or no edition;
`,(0,r.jsx)(t.a,{href:"#tests-per-rule",children:"Tests per rule"}),` lists them (see
`,(0,r.jsx)(t.a,{href:"/reference/standards.html#how-to-verify",children:"How to verify"}),`). n/m* = not machine-checkable:
no software can check it from the delivered files, so it is not counted as checkable.
Each rule a requirement names links to the rule under `,(0,r.jsx)(t.a,{href:"#rules",children:"Rules"}),"."]})]}),`
`,(0,r.jsxs)(a.j,{cond:!e.data.requirementList,children:[(0,r.jsxs)(t.p,{children:[(0,r.jsxs)(a.j,{cond:"—"!==e.data.editions,children:["Editions: ",e.data.editions,". "]}),(0,r.jsxs)(t.strong,{children:[e.data.status,"."]})," ",(0,r.jsx)(a.E,{html:e.data.note})]}),(0,r.jsx)(t.p,{children:"There is no requirement list for this standard yet, so its requirements are not counted."})]}),`
`,(e.data.sections??[]).map(e=>(0,r.jsx)(o,{s:e},e.edition)),`
`,(0,r.jsxs)(a.j,{cond:e.data.uncounted?.length>0,children:[(0,r.jsxs)(t.h2,{id:"rules-without-a-requirement",children:[(0,r.jsx)(t.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#rules-without-a-requirement",children:"#"}),"Rules without a requirement"]}),(0,r.jsx)(t.p,{children:`These rules check something the standard states without a "shall" in some
edition, so no requirement of that edition names them.`}),(0,r.jsx)(a.G,{rows:e.data.uncounted??[]})]}),`
`,(0,r.jsxs)(a.j,{cond:e.data.rules,children:[(0,r.jsxs)(t.h2,{id:"rules",children:[(0,r.jsx)(t.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#rules",children:"#"}),"Rules"]}),(0,r.jsxs)(t.p,{children:[`Every rule imferno reports for this standard, per edition: its code, the
severity it has unless `,(0,r.jsx)(t.a,{href:"/guide/config.html",children:"configured"}),` otherwise, what it
reports, and the requirements above that it checks (or of the other
standards that name it), and its test package: the recipe of a generated
package with exactly that fault (see
`,(0,r.jsx)(t.a,{href:"/guide/testing.html#test-packages",children:"How imferno is tested"}),`), or why it has none.
`,(0,r.jsx)(t.code,{children:"✓"})," marks a rule checked against that edition's text; ",(0,r.jsx)(t.code,{children:"†"}),` a clause known or
suspected to be wrong. `,(0,r.jsx)(t.a,{href:"/reference/codes.html",children:"Rule Codes"}),` lists every code of
every standard.`]}),(0,r.jsx)(a.$,{rules:e.data.rules})]}),`
`,(0,r.jsxs)(a.j,{cond:e.data.requirementList,children:[(0,r.jsxs)(t.h2,{id:"tests-per-rule",children:[(0,r.jsx)(t.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#tests-per-rule",children:"#"}),"Tests per rule"]}),(0,r.jsxs)(t.p,{children:[`The tests that assert each rule named above fires, in any edition. Which
edition a test names is in `,(0,r.jsx)("a",{href:"../../traceability.json",children:"traceability.json"}),"."]}),(0,r.jsx)(a.P,{rows:e.data.testsPerRule??[]})]})]})}function h(){let e=arguments.length>0&&void 0!==arguments[0]?arguments[0]:{},{wrapper:t}={...n.R(),...e.components};return t?(0,r.jsx)(t,{...e,children:(0,r.jsx)(d,{...e})}):d(e)}o.__RSPRESS_PAGE_META={},o.__RSPRESS_PAGE_META["templates%2Fedition.mdx"]={toc:[],title:"",headingTitle:"",frontmatter:{}},h.__RSPRESS_PAGE_META={},h.__RSPRESS_PAGE_META["templates%2Fstandard.mdx"]={toc:[],title:"",headingTitle:"",frontmatter:{}}}}]);