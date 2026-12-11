const {test} = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const script = fs.readFileSync(path.join(__dirname, '../src/agreement.js'), 'utf8');
function run({checked = false, present = true, valid = true, responds = true} = {}) {
    let clicks = 0;
    const checkbox = {type: 'checkbox', checked, click() { clicks++; if (responds) this.checked = !this.checked; }};
    const wrapper = {contains: el => el === checkbox, textContent: valid ? '我已阅读并同意《填答者协议》和《隐私条款》' : '其他选项'};
    const document = {querySelector: selector => selector === '#checkxiexi' ? (present ? checkbox : null) : wrapper};
    vm.runInNewContext(script, {document});
    return {checked: checkbox.checked, clicks};
}
test('勾选协议框', () => assert.deepEqual(run(), {checked:true, clicks:1}));
test('已勾选时保持状态', () => assert.deepEqual(run({checked:true}), {checked:true, clicks:0}));
test('无协议框时正常结束', () => assert.equal(run({present:false}).clicks, 0));
test('不勾选结构不匹配的选项', () => assert.throws(() => run({valid:false}), /结构发生变化/));
test('勾选失败时明确报错', () => assert.throws(() => run({responds:false}), /未能勾选/));
