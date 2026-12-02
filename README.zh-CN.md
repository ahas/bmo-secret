**[English](README.md)** | [한국어](README.ko.md) | [日本語](README.ja.md) | **简体中文**

# bmo-secret

秘密信息的存储。部署把秘密保存为一个文件夹里的文件，每个单元按文件名直接读取自己需要的那个秘密；本服务
是唯一被允许按调用的指示写入该文件夹的手。空间按不透明的所有者键每个一份，不含任何组织概念：持有承载
令牌的一方指明空间，存储就打开该键的文件夹。这个键意味着什么、属于谁、谁可以使用，都由调用的一方判断。
值只写入，绝不通过 HTTP 读回：路由只回答名称、大小、最后修改的时间以及文件各行的键。它不调用任何其他
单元，可以单独安装运行。

## 结构

| 文件夹 | 内容 |
|---|---|
| `src/` | 服务包：存储、路由、客户端、OpenAPI 文档，以及提供这些服务并作为终端命令的二进制 |
| `examples/` | 打印本仓库保存的 OpenAPI 文档的程序 |
| `tests/` | 仓库自身的检查与服务的测试 |
| `deploy/` | 部署从部署树链接的 systemd 用户单元 |
| `docs/` | 关于本服务做什么的规范文档，以及它的 OpenAPI 文档 |

根目录放着包的 Cargo 清单、版本号、`testbed.toml`、`install.toml`、`rustfmt.toml`、`CLAUDE.md`，以及
`LICENSE` 中的 MIT 许可证。

## 文档

| 文档 | 说明 |
|---|---|
| `docs/api.md` | 边界：传输格式、空间、路由、响应码、二进制的命令与已部署的服务 |
| `docs/openapi.json` | 由代码生成的 OpenAPI 3.1 文档，即契约本身 |
| `docs/store.md` | 文件文件夹：什么位于何处、空间键、名称、权限模式、写入，以及从文件中读取的内容 |
| `docs/PERSONAL-DATA.md` | 本仓库任何文件都不得保存的个人信息、用以替代的内容，以及读取全部文件的检查 |

## 单独运行

本服务只需要三样东西：要保存的文件夹、要应答的地址、要校验的令牌。

```sh
bmo-secret --listen 127.0.0.1:3242 --dir ./env --token-file ./token
bmo-secret ls                        # 空间中的名称，以及每个名称最后修改的时间
bmo-secret put card.token            # 写入一个值，询问时不回显
bmo-secret rm card.token             # 删除名称，其值保留为 `card.token.previous`
```

如果部署留在二进制旁边的 `settings.toml` 在原位，就无需参数，同样这三个命令会到达正在运行的服务。
