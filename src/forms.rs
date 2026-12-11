#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum FormKind {
    #[default]
    Wuda,
    Paper,
}
impl FormKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wuda => "武大报销单登记",
            Self::Paper => "论文报销登记",
        }
    }
    pub fn url(self) -> &'static str {
        match self {
            Self::Wuda => "https://v.wjx.cn/vm/PpEfY67.aspx",
            Self::Paper => "https://v.wjx.cn/vm/YmuukWE.aspx",
        }
    }
    pub fn image_count(self) -> usize {
        if self == Self::Paper {
            2
        } else {
            1
        }
    }
    pub fn labels(self) -> [&'static str; 7] {
        match self {
            Self::Wuda => [
                "项目负责人（主管人）姓名",
                "负责人科室",
                "预约单号 / 劳务费条码数字",
                "总金额（元）",
                "报销内容",
                "经办人姓名",
                "经办人手机号码",
            ],
            Self::Paper => [
                "科研处报销信息序号（纯数字）",
                "第一作者姓名（所有）",
                "通讯作者姓名（所有）",
                "实际报销金额（元，最多20000）",
                "经办人姓名",
                "经办人联系电话",
                "财务系统版面费报销单单据号",
            ],
        }
    }
    pub fn checks(self) -> [&'static str; 7] {
        match self {
            Self::Wuda => [
                "项目负责人",
                "科室",
                "预约单号",
                "总金额",
                "报销内容",
                "经办人姓名",
                "联系方式",
            ],
            Self::Paper => [
                "序号",
                "第一作者",
                "通讯作者",
                "实际报销金额",
                "经办人",
                "联系电话",
                "单据号",
            ],
        }
    }
    pub fn phone_index(self) -> usize {
        if self == Self::Paper {
            5
        } else {
            6
        }
    }
}
